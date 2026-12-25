//! Dynamic Data Engine for PolyPanel (Rust parity with `backends/laravel-php`).
//!
//! Provides unified schema-less persistence (`dynamic_records` + `dynamic_record_indexes`),
//! server-side `SchemaValidatorNormalizer` (validation, unknown-field stripping, `visibleWhen`
//! enforcement, and type normalization), and `DynamicRecordStore`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use laravel::db::{Value as DbValue, Values, col};
use laravel::http::{IntoResponse, Response};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use laravel::{Error, Result};
use serde_json::{Map, Number, Value, json};

use crate::engine::{SchemaEngine, SchemaRecord};
use crate::handlers::{ListQuery, notify, say};
use crate::logic::DeclarativeLogic;
use crate::panel::Panel;
use crate::record::Record;

/// Table storing dynamic module records as versioned JSON payloads.
pub const RECORDS_TABLE: &str = "dynamic_records";

/// Table storing indexed scalar values extracted from `dynamic_records.payload`.
pub const INDEXES_TABLE: &str = "dynamic_record_indexes";

/// Migration written by `polypanel:dynamic-tables`.
pub(crate) const MIGRATION: &str = r#"use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dynamic_records", |table| {
            table.id();
            table.string("schema_key").index();
            table.integer("schema_version").default(1);
            table.string("tenant_id").nullable().index();
            table.string("context").nullable().index();
            table.text("payload");
            table.text("meta").nullable();
            table.timestamp("deleted_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("dynamic_record_indexes", |table| {
            table.id();
            table.big_integer("record_id").index();
            table.string("schema_key").index();
            table.string("field_path").index();
            table.string("val_string").nullable().index();
            table.double("val_number").nullable().index();
            table.string("val_date").nullable().index();
        })
        .await
}

pub async fn rollback(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().drop_if_exists("dynamic_record_indexes").await?;
    tx.schema().drop_if_exists("dynamic_records").await
}
"#;

const LAYOUT_KINDS: &[&str] = &["section", "grid", "flex", "fieldset", "tabs", "tab", "wizard", "step"];

/// Validates and normalizes submitted payloads against a stored [`SchemaRecord`].
///
/// Enforces required rules, types, min/max bounds, select options, and `visibleWhen` conditions,
/// while stripping any unknown keys not declared in the schema.
pub struct SchemaValidatorNormalizer;

impl SchemaValidatorNormalizer {
    /// Validate and normalize `input` against `schema_record`.
    pub fn validate_and_normalize(
        schema_record: &SchemaRecord,
        input: &Map<String, Value>,
        is_update: bool,
        existing_payload: Option<&Map<String, Value>>,
    ) -> Result<Map<String, Value>> {
        let fields = Self::flatten_form_fields(&schema_record.schema);
        let mut invalid = InvalidInput::default();
        let mut normalized = Map::new();

        for field in fields {
            let Some(obj) = field.as_object() else {
                continue;
            };
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            if obj.get("disabled").and_then(Value::as_bool).unwrap_or(false)
                || obj.get("readOnly").and_then(Value::as_bool).unwrap_or(false)
            {
                continue;
            }
            if !Self::is_visible(obj, input) {
                continue;
            }

            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("text");
            let required = obj.get("required").and_then(Value::as_bool).unwrap_or(false);
            let raw = input.get(name);

            let is_blank = match raw {
                None | Some(Value::Null) => true,
                Some(Value::String(s)) => s.trim().is_empty(),
                Some(Value::Array(arr)) => arr.is_empty(),
                _ => false,
            };

            if kind == "password" && is_update && is_blank {
                if let Some(prev) = existing_payload.and_then(|m| m.get(name)) {
                    normalized.insert(name.to_owned(), prev.clone());
                }
                continue;
            }

            if required && is_blank {
                invalid.add(name.to_owned(), format!("The {name} field is required."));
                continue;
            }

            if is_blank {
                if raw.is_some() {
                    normalized.insert(name.to_owned(), Value::Null);
                } else if is_update && let Some(prev) = existing_payload.and_then(|m| m.get(name)) {
                    normalized.insert(name.to_owned(), prev.clone());
                }
                continue;
            }

            let value = raw.expect("checked non-blank");
            match Self::validate_and_cast_value(name, kind, obj, value) {
                Ok(casted) => {
                    normalized.insert(name.to_owned(), casted);
                }
                Err(msg) => {
                    invalid.add(name.to_owned(), msg);
                }
            }
        }

        if !invalid.is_empty() {
            return Err(invalid.into());
        }

        Ok(normalized)
    }

    /// Extract default values for all leaf form fields in `schema`.
    pub fn defaults(schema: &Value) -> Map<String, Value> {
        let mut defaults = Map::new();
        for field in Self::flatten_form_fields(schema) {
            let Some(obj) = field.as_object() else {
                continue;
            };
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            if let Some(default) = obj.get("default") {
                defaults.insert(name.to_owned(), default.clone());
                continue;
            }
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("text");
            let multiple = obj.get("multiple").and_then(Value::as_bool).unwrap_or(false);
            let fallback = match kind {
                "toggle" | "checkbox" => Value::Bool(false),
                "checkbox_list" | "tags_input" | "repeater" | "builder" => Value::Array(Vec::new()),
                _ if multiple => Value::Array(Vec::new()),
                _ => Value::String(String::new()),
            };
            defaults.insert(name.to_owned(), fallback);
        }
        defaults
    }

    /// Collect all leaf fields recursively from `schema.form.fields`.
    pub fn flatten_form_fields(schema: &Value) -> Vec<&Value> {
        let mut out = Vec::new();
        if let Some(fields) = schema
            .get("form")
            .and_then(|f| f.get("fields"))
            .and_then(Value::as_array)
        {
            Self::collect_leaves(fields, &mut out);
        }
        out
    }

    /// Collect field names and kinds that should be indexed in `dynamic_record_indexes`.
    pub fn indexed_fields(schema: &Value) -> Vec<(String, String)> {
        let mut kinds_by_name: HashMap<String, String> = HashMap::new();
        let mut indexed: HashMap<String, String> = HashMap::new();

        for field in Self::flatten_form_fields(schema) {
            let Some(obj) = field.as_object() else {
                continue;
            };
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("text").to_owned();
            kinds_by_name.insert(name.to_owned(), kind.clone());
            if obj.get("indexed").and_then(Value::as_bool).unwrap_or(false) {
                indexed.insert(name.to_owned(), kind);
            }
        }

        if let Some(columns) = schema
            .get("table")
            .and_then(|t| t.get("columns"))
            .and_then(Value::as_array)
        {
            for col_val in columns {
                let Some(obj) = col_val.as_object() else {
                    continue;
                };
                let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
                let searchable = obj.get("searchable").and_then(Value::as_bool).unwrap_or(false);
                let sortable = obj.get("sortable").and_then(Value::as_bool).unwrap_or(false);
                if !name.is_empty() && (searchable || sortable) {
                    let kind = kinds_by_name.get(name).cloned().unwrap_or_else(|| "text".to_owned());
                    indexed.insert(name.to_owned(), kind);
                }
            }
        }

        if let Some(filters) = schema
            .get("table")
            .and_then(|t| t.get("filters"))
            .and_then(Value::as_array)
        {
            for filter_val in filters {
                let Some(obj) = filter_val.as_object() else {
                    continue;
                };
                let name = obj
                    .get("column")
                    .or_else(|| obj.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if !name.is_empty() && name != "deleted_at" {
                    let kind = kinds_by_name.get(name).cloned().unwrap_or_else(|| "text".to_owned());
                    indexed.insert(name.to_owned(), kind);
                }
            }
        }

        let mut pairs: Vec<(String, String)> = indexed.into_iter().collect();
        pairs.sort_by(|a, b| a.0.cmp(&b.0));
        pairs
    }

    fn collect_leaves<'a>(fields: &'a [Value], out: &mut Vec<&'a Value>) {
        for field in fields {
            let Some(obj) = field.as_object() else {
                continue;
            };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("");
            if LAYOUT_KINDS.contains(&kind) {
                if let Some(children) = obj.get("schema").and_then(Value::as_array) {
                    Self::collect_leaves(children, out);
                }
            } else {
                out.push(field);
            }
        }
    }

    fn is_visible(field: &Map<String, Value>, input: &Map<String, Value>) -> bool {
        let Some(cond) = field.get("visibleWhen").and_then(Value::as_object) else {
            return true;
        };
        let Some(target) = cond.get("field").and_then(Value::as_str) else {
            return true;
        };
        let actual = input.get(target);
        let filled = cond.get("filled").and_then(Value::as_bool).unwrap_or(false);
        let negate = cond.get("negate").and_then(Value::as_bool).unwrap_or(false);

        let matches = if filled {
            match actual {
                None | Some(Value::Null) => false,
                Some(Value::String(s)) => !s.is_empty(),
                Some(Value::Array(a)) => !a.is_empty(),
                _ => true,
            }
        } else {
            let expected_values = cond
                .get("values")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            expected_values
                .iter()
                .any(|exp| actual.is_some_and(|act| act == exp || value_as_string(act) == value_as_string(exp)))
        };

        if negate { !matches } else { matches }
    }

    fn validate_and_cast_value(
        name: &str,
        kind: &str,
        spec: &Map<String, Value>,
        value: &Value,
    ) -> std::result::Result<Value, String> {
        match kind {
            "number" | "slider" => {
                let num = match value {
                    Value::Number(n) => n.as_f64(),
                    Value::String(s) => s.trim().parse::<f64>().ok(),
                    _ => None,
                }
                .ok_or_else(|| format!("field `{name}` must be numeric"))?;

                if let Some(min) = spec.get("min").and_then(Value::as_f64)
                    && num < min
                {
                    return Err(format!("field `{name}` must be at least {min}"));
                }
                if let Some(max) = spec.get("max").and_then(Value::as_f64)
                    && num > max
                {
                    return Err(format!("field `{name}` must be at most {max}"));
                }

                if num.fract() == 0.0 && num >= (i64::MIN as f64) && num <= (i64::MAX as f64) {
                    Ok(Value::Number(Number::from(num as i64)))
                } else {
                    Number::from_f64(num)
                        .map(Value::Number)
                        .ok_or_else(|| format!("field `{name}` is not a valid finite number"))
                }
            }
            "toggle" | "checkbox" => {
                let b = match value {
                    Value::Bool(b) => Some(*b),
                    Value::Number(n) => match n.as_i64() {
                        Some(0) => Some(false),
                        Some(1) => Some(true),
                        _ => None,
                    },
                    Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                        "true" | "1" | "yes" | "on" => Some(true),
                        "false" | "0" | "no" | "off" => Some(false),
                        _ => None,
                    },
                    _ => None,
                }
                .ok_or_else(|| format!("field `{name}` must be a boolean"))?;
                Ok(Value::Bool(b))
            }
            "email" => {
                let s = value
                    .as_str()
                    .ok_or_else(|| format!("field `{name}` must be a string"))?;
                if !s.contains('@') || !s.contains('.') {
                    return Err(format!("field `{name}` must be a valid email address"));
                }
                Ok(Value::String(s.to_owned()))
            }
            "select" | "radio" | "toggle_buttons" => {
                if spec.get("multiple").and_then(Value::as_bool).unwrap_or(false) {
                    if value.is_array() {
                        return Ok(value.clone());
                    }
                    return Err(format!("field `{name}` must be an array"));
                }
                let val_str = value_as_string(value);
                if let Some(options) = spec.get("options").and_then(Value::as_array) {
                    let allowed: HashSet<String> = options
                        .iter()
                        .filter_map(|o| o.get("value").map(value_as_string))
                        .collect();
                    if !allowed.is_empty() && !allowed.contains(&val_str) {
                        return Err(format!("field `{name}` has invalid option `{val_str}`"));
                    }
                }
                Ok(value.clone())
            }
            "text" | "textarea" | "password" | "code_editor" | "markdown_editor" | "rich_editor" => {
                let s = value
                    .as_str()
                    .ok_or_else(|| format!("field `{name}` must be a string"))?;
                let char_len = s.chars().count();
                if let Some(min_len) = spec.get("minLength").and_then(Value::as_u64)
                    && (char_len as u64) < min_len
                {
                    return Err(format!("field `{name}` must be at least {min_len} characters"));
                }
                if let Some(max_len) = spec.get("maxLength").and_then(Value::as_u64)
                    && (char_len as u64) > max_len
                {
                    return Err(format!("field `{name}` must be at most {max_len} characters"));
                }
                Ok(Value::String(s.to_owned()))
            }
            _ => Ok(value.clone()),
        }
    }
}

fn value_as_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { "1" } else { "0" }.to_owned(),
        other => other.to_string(),
    }
}

/// Query parameters for paginating dynamic records through [`DynamicRecordStore::paginate`].
#[derive(Debug, Clone, Default)]
pub struct DynamicQuery {
    pub search: String,
    pub sort: Option<String>,
    pub descending: bool,
    pub per_page: u64,
    pub page: u64,
    pub filters: HashMap<String, String>,
}

/// Unified CRUD and index-backed storage engine over `dynamic_records` and `dynamic_record_indexes`.
pub struct DynamicRecordStore {
    engine: Arc<SchemaEngine>,
    records_table: String,
    indexes_table: String,
}

impl DynamicRecordStore {
    pub fn new(engine: Arc<SchemaEngine>) -> Self {
        Self {
            engine,
            records_table: RECORDS_TABLE.to_owned(),
            indexes_table: INDEXES_TABLE.to_owned(),
        }
    }

    pub async fn create(
        &self,
        schema: &SchemaRecord,
        payload: &Map<String, Value>,
        tenant_id: Option<&str>,
        context: Option<&str>,
        meta: Option<&Value>,
    ) -> Result<Value> {
        let mut computed_payload = payload.clone();
        DeclarativeLogic::apply_computed_fields(&schema.schema, &mut computed_payload);
        let now = laravel::time::Timestamp::now().to_string();
        let encoded_payload = serde_json::to_string(&computed_payload)?;
        let encoded_meta = meta.map(serde_json::to_string).transpose()?;
        let records_table = self.records_table.clone();
        let indexes_table = self.indexes_table.clone();
        let schema_key = schema.key.clone();
        let schema_version = i64::from(schema.version);
        let tenant_id = tenant_id.map(str::to_owned);
        let context = context.map(str::to_owned);
        let indexed_rows = build_index_rows(schema, &computed_payload);

        let id = laravel::db::transaction(async move |_tx| {
            let mut values = Values::new()
                .set("schema_key", schema_key.as_str())
                .set("schema_version", schema_version)
                .set("payload", encoded_payload)
                .set("created_at", now.as_str())
                .set("updated_at", now.as_str());

            if let Some(tid) = tenant_id.as_deref() {
                values = values.set("tenant_id", tid);
            }
            if let Some(ctx) = context.as_deref() {
                values = values.set("context", ctx);
            }
            if let Some(m) = encoded_meta {
                values = values.set("meta", m);
            }

            let id = laravel::db::table(records_table.as_str())
                .insert_get_id(values, "id")
                .await?;

            write_index_rows(&indexes_table, id, &schema_key, &indexed_rows).await?;
            Ok(id)
        })
        .await?;

        self.find_with_schema(schema, id, false)
            .await?
            .ok_or_else(|| Error::msg("failed to reload created dynamic record"))
    }

    pub async fn update(&self, schema: &SchemaRecord, id: i64, payload: &Map<String, Value>) -> Result<Option<Value>> {
        let existing = self.find_with_schema(schema, id, false).await?;
        if existing.is_none() {
            return Ok(None);
        }

        let mut computed_payload = payload.clone();
        DeclarativeLogic::apply_computed_fields(&schema.schema, &mut computed_payload);
        let now = laravel::time::Timestamp::now().to_string();
        let encoded_payload = serde_json::to_string(&computed_payload)?;
        let records_table = self.records_table.clone();
        let indexes_table = self.indexes_table.clone();
        let schema_key = schema.key.clone();
        let schema_version = i64::from(schema.version);
        let indexed_rows = build_index_rows(schema, &computed_payload);

        laravel::db::transaction(async move |_tx| {
            laravel::db::table(records_table.as_str())
                .filter(col("schema_key").eq(schema_key.as_str()))
                .filter(col("id").eq(id))
                .update(
                    Values::new()
                        .set("schema_version", schema_version)
                        .set("payload", encoded_payload)
                        .set("updated_at", now.as_str()),
                )
                .await?;

            write_index_rows(&indexes_table, id, &schema_key, &indexed_rows).await?;
            Ok(())
        })
        .await?;

        self.find_with_schema(schema, id, false).await
    }

    pub async fn find(&self, schema_key: &str, id: i64, with_trashed: bool) -> Result<Option<Value>> {
        let resolved = self.engine.get(schema_key, None).await?;
        let mut query = laravel::db::table(self.records_table.as_str())
            .filter(col("schema_key").eq(schema_key))
            .filter(col("id").eq(id));

        if !with_trashed {
            query = query.filter(col("deleted_at").is_null());
        }

        let Some(row) = query.first::<Record>().await? else {
            return Ok(None);
        };
        let soft_deletes = resolved.as_ref().map(schema_soft_deletes).unwrap_or(true);
        Ok(Some(Self::hydrate_row(&row, soft_deletes, resolved.as_ref())))
    }

    pub async fn find_with_schema(&self, schema: &SchemaRecord, id: i64, with_trashed: bool) -> Result<Option<Value>> {
        let mut query = laravel::db::table(self.records_table.as_str())
            .filter(col("schema_key").eq(schema.key.as_str()))
            .filter(col("id").eq(id));

        if !with_trashed {
            query = query.filter(col("deleted_at").is_null());
        }

        let Some(row) = query.first::<Record>().await? else {
            return Ok(None);
        };
        Ok(Some(Self::hydrate_row(&row, schema_soft_deletes(schema), Some(schema))))
    }

    pub async fn delete(&self, schema_key: &str, id: i64, soft_deletes: bool) -> Result<bool> {
        if soft_deletes {
            let now = laravel::time::Timestamp::now().to_string();
            let affected = laravel::db::table(self.records_table.as_str())
                .filter(col("schema_key").eq(schema_key))
                .filter(col("id").eq(id))
                .filter(col("deleted_at").is_null())
                .update(Values::new().set("deleted_at", now.as_str()))
                .await?;
            return Ok(affected > 0);
        }

        self.force_delete(schema_key, id).await
    }

    pub async fn bulk_delete(&self, schema_key: &str, ids: &[i64], soft_deletes: bool) -> Result<u64> {
        if ids.is_empty() {
            return Ok(0);
        }

        if soft_deletes {
            let now = laravel::time::Timestamp::now().to_string();
            let keys: Vec<DbValue<'static>> = ids.iter().copied().map(|id| DbValue::BigInteger(Some(id))).collect();
            return laravel::db::table(self.records_table.as_str())
                .filter(col("schema_key").eq(schema_key))
                .filter(col("id").is_in(keys))
                .filter(col("deleted_at").is_null())
                .update(Values::new().set("deleted_at", now.as_str()))
                .await;
        }

        self.bulk_force_delete(schema_key, ids).await
    }

    pub async fn restore(&self, schema_key: &str, id: i64) -> Result<bool> {
        let now = laravel::time::Timestamp::now().to_string();
        let affected = laravel::db::table(self.records_table.as_str())
            .filter(col("schema_key").eq(schema_key))
            .filter(col("id").eq(id))
            .filter(col("deleted_at").is_not_null())
            .update(
                Values::new()
                    .set("deleted_at", Option::<String>::None)
                    .set("updated_at", now.as_str()),
            )
            .await?;
        Ok(affected > 0)
    }

    pub async fn bulk_restore(&self, schema_key: &str, ids: &[i64]) -> Result<u64> {
        if ids.is_empty() {
            return Ok(0);
        }
        let now = laravel::time::Timestamp::now().to_string();
        let keys: Vec<DbValue<'static>> = ids.iter().copied().map(|id| DbValue::BigInteger(Some(id))).collect();
        laravel::db::table(self.records_table.as_str())
            .filter(col("schema_key").eq(schema_key))
            .filter(col("id").is_in(keys))
            .filter(col("deleted_at").is_not_null())
            .update(
                Values::new()
                    .set("deleted_at", Option::<String>::None)
                    .set("updated_at", now.as_str()),
            )
            .await
    }

    pub async fn force_delete(&self, schema_key: &str, id: i64) -> Result<bool> {
        let records_table = self.records_table.clone();
        let indexes_table = self.indexes_table.clone();
        let schema_key = schema_key.to_owned();

        let affected = laravel::db::transaction(async move |_tx| {
            laravel::db::table(indexes_table.as_str())
                .filter(col("record_id").eq(id))
                .delete()
                .await?;

            laravel::db::table(records_table.as_str())
                .filter(col("schema_key").eq(schema_key.as_str()))
                .filter(col("id").eq(id))
                .delete()
                .await
        })
        .await?;

        Ok(affected > 0)
    }

    pub async fn bulk_force_delete(&self, schema_key: &str, ids: &[i64]) -> Result<u64> {
        if ids.is_empty() {
            return Ok(0);
        }
        let records_table = self.records_table.clone();
        let indexes_table = self.indexes_table.clone();
        let schema_key = schema_key.to_owned();
        let ids_owned = ids.to_vec();

        laravel::db::transaction(async move |_tx| {
            let idx_keys: Vec<DbValue<'static>> = ids_owned
                .iter()
                .copied()
                .map(|id| DbValue::BigInteger(Some(id)))
                .collect();
            let rec_keys: Vec<DbValue<'static>> = ids_owned
                .iter()
                .copied()
                .map(|id| DbValue::BigInteger(Some(id)))
                .collect();

            laravel::db::table(indexes_table.as_str())
                .filter(col("record_id").is_in(idx_keys))
                .delete()
                .await?;

            laravel::db::table(records_table.as_str())
                .filter(col("schema_key").eq(schema_key.as_str()))
                .filter(col("id").is_in(rec_keys))
                .delete()
                .await
        })
        .await
    }

    /// Paginate dynamic records with index-backed search, filtering, and sorting.
    pub async fn paginate(&self, schema: &SchemaRecord, query: &DynamicQuery) -> Result<Value> {
        let soft_deletes = schema_soft_deletes(schema);
        let per_page = query.per_page.max(1);
        let requested_page = query.page.max(1);

        // Narrow candidate record IDs via `dynamic_record_indexes` for search & defined filters.
        let mut candidate_ids: Option<HashSet<i64>> = None;

        let search = query.search.trim();
        let searchable = searchable_columns(&schema.schema);
        if !search.is_empty() && !searchable.is_empty() {
            let fields: Vec<DbValue<'static>> = searchable
                .into_iter()
                .map(|s| DbValue::Text(Some(std::borrow::Cow::Owned(s))))
                .collect();
            let matches = laravel::db::table(self.indexes_table.as_str())
                .select(["record_id"])
                .filter(col("schema_key").eq(schema.key.as_str()))
                .filter(col("field_path").is_in(fields))
                .filter(col("val_string").contains(search))
                .get::<Record>()
                .await?;
            let found: HashSet<i64> = matches
                .iter()
                .filter_map(|row| row.0.get("record_id").and_then(Value::as_i64))
                .collect();
            intersect_ids(&mut candidate_ids, found);
        }

        if let Some(table_filters) = schema
            .schema
            .get("table")
            .and_then(|t| t.get("filters"))
            .and_then(Value::as_array)
        {
            for filter in table_filters {
                let Some(obj) = filter.as_object() else {
                    continue;
                };
                let name = obj.get("name").and_then(Value::as_str).unwrap_or("");
                if name.is_empty() || name == "trashed" {
                    continue;
                }
                let Some(raw_val) = query.filters.get(name).map(|v| v.trim()).filter(|v| !v.is_empty()) else {
                    continue;
                };
                let column = obj.get("column").and_then(Value::as_str).unwrap_or(name);
                let filter_type = obj.get("type").and_then(Value::as_str).unwrap_or("select");
                let expected = if filter_type == "ternary" {
                    if raw_val == "true" || raw_val == "1" { "1" } else { "0" }
                } else {
                    raw_val
                };

                let matches = laravel::db::table(self.indexes_table.as_str())
                    .select(["record_id"])
                    .filter(col("schema_key").eq(schema.key.as_str()))
                    .filter(col("field_path").eq(column))
                    .filter(col("val_string").eq(expected))
                    .get::<Record>()
                    .await?;
                let found: HashSet<i64> = matches
                    .iter()
                    .filter_map(|row| row.0.get("record_id").and_then(Value::as_i64))
                    .collect();
                intersect_ids(&mut candidate_ids, found);
            }
        }

        if candidate_ids.as_ref().is_some_and(HashSet::is_empty) {
            return Ok(empty_page(per_page));
        }

        let trashed_filter = query.filters.get("trashed").map(String::as_str).unwrap_or("");
        let apply_base = |mut builder: laravel::db::Builder, qualified: bool| {
            let prefix = if qualified {
                format!("{}.", self.records_table)
            } else {
                String::new()
            };
            builder = builder.filter(col(format!("{prefix}schema_key")).eq(schema.key.as_str()));
            if soft_deletes {
                if trashed_filter == "only" {
                    builder = builder.filter(col(format!("{prefix}deleted_at")).is_not_null());
                } else if trashed_filter != "with" {
                    builder = builder.filter(col(format!("{prefix}deleted_at")).is_null());
                }
            }
            if let Some(ids) = &candidate_ids {
                let keys: Vec<DbValue<'static>> = ids.iter().copied().map(|id| DbValue::BigInteger(Some(id))).collect();
                builder = builder.filter(col(format!("{prefix}id")).is_in(keys));
            }
            builder
        };

        let total = apply_base(laravel::db::table(self.records_table.as_str()), false)
            .count()
            .await?;
        if total == 0 {
            return Ok(empty_page(per_page));
        }

        let last_page = total.div_ceil(per_page).max(1);
        let page = requested_page.min(last_page);
        let offset = (page - 1) * per_page;

        let sortable = sortable_columns(&schema.schema);
        let sort_field = query.sort.as_deref().unwrap_or("id");
        let desc = query.descending;

        let rows = if matches!(sort_field, "id" | "created_at" | "updated_at") {
            let order_col = col(sort_field);
            apply_base(laravel::db::table(self.records_table.as_str()), false)
                .order_by(if desc { order_col.desc() } else { order_col.asc() })
                .offset(offset)
                .limit(per_page)
                .get::<Record>()
                .await?
        } else if sortable.iter().any(|c| c == sort_field) {
            let tbl = self.records_table.as_str();
            let select_cols = [
                format!("{tbl}.id"),
                format!("{tbl}.schema_key"),
                format!("{tbl}.schema_version"),
                format!("{tbl}.tenant_id"),
                format!("{tbl}.context"),
                format!("{tbl}.payload"),
                format!("{tbl}.meta"),
                format!("{tbl}.deleted_at"),
                format!("{tbl}.created_at"),
                format!("{tbl}.updated_at"),
            ];
            let join_cond = col("sidx.record_id").eq(col(format!("{tbl}.id")))
                & col("sidx.schema_key").eq(schema.key.as_str())
                & col("sidx.field_path").eq(sort_field);

            let num_col = col("sidx.val_number");
            let str_col = col("sidx.val_string");
            let id_col = col(format!("{tbl}.id"));

            let joined = laravel::db::table(tbl)
                .left_join(format!("{} as sidx", self.indexes_table), join_cond)
                .select(select_cols);

            apply_base(joined, true)
                .order_by(if desc { num_col.desc() } else { num_col.asc() })
                .order_by(if desc { str_col.desc() } else { str_col.asc() })
                .order_by(if desc { id_col.desc() } else { id_col.asc() })
                .offset(offset)
                .limit(per_page)
                .get::<Record>()
                .await?
        } else {
            apply_base(laravel::db::table(self.records_table.as_str()), false)
                .order_by(col("id").desc())
                .offset(offset)
                .limit(per_page)
                .get::<Record>()
                .await?
        };

        let data: Vec<Value> = rows
            .iter()
            .map(|row| Self::hydrate_row(row, soft_deletes, Some(schema)))
            .collect();
        let from = offset + 1;
        let to = (offset + per_page).min(total);

        Ok(json!({
            "data": data,
            "current_page": page,
            "last_page": last_page,
            "per_page": per_page,
            "from": from,
            "to": to,
            "total": total,
            "links": [],
        }))
    }

    /// Rebuild `dynamic_record_indexes` for one or all schemas.
    pub async fn reindex(&self, schema_key: Option<&str>) -> Result<usize> {
        let mut query = laravel::db::table(self.records_table.as_str());
        if let Some(key) = schema_key {
            query = query.filter(col("schema_key").eq(key));
        }

        let rows = query.get::<Record>().await?;
        let mut count = 0usize;

        for row in &rows {
            let Some(id) = row.0.get("id").and_then(Value::as_i64) else {
                continue;
            };
            let Some(key) = row.0.get("schema_key").and_then(Value::as_str) else {
                continue;
            };
            let version = row
                .0
                .get("schema_version")
                .and_then(Value::as_i64)
                .map(|v| v.max(1) as u32);

            let schema = match self.engine.get(key, version).await? {
                Some(s) => s,
                None => match self.engine.get(key, None).await? {
                    Some(s) => s,
                    None => continue,
                },
            };

            let payload = match row.0.get("payload") {
                Some(Value::String(raw)) => serde_json::from_str::<Map<String, Value>>(raw).unwrap_or_default(),
                Some(Value::Object(map)) => map.clone(),
                _ => Map::new(),
            };

            let indexes_table = self.indexes_table.clone();
            let schema_key_owned = schema.key.clone();
            let indexed_rows = build_index_rows(&schema, &payload);
            laravel::db::transaction(async move |_tx| {
                write_index_rows(&indexes_table, id, &schema_key_owned, &indexed_rows).await
            })
            .await?;
            count += 1;
        }

        Ok(count)
    }

    /// Resolve select options for a Hybrid Relation (`dynamic ↔ dynamic` or `dynamic ↔ SQL table`).
    pub async fn resolve_relation_options(&self, relation: &Value, limit: u64) -> Result<Vec<Value>> {
        let Some(obj) = relation.as_object() else {
            return Ok(Vec::new());
        };
        let target = obj.get("target").and_then(Value::as_str).unwrap_or("");

        if target == "dynamic" {
            let target_key = obj.get("schema_key").and_then(Value::as_str).unwrap_or("").trim();
            let title_field = obj.get("title_field").and_then(Value::as_str).unwrap_or("").trim();
            if target_key.is_empty() || title_field.is_empty() {
                return Ok(Vec::new());
            }
            let rows = laravel::db::table(self.records_table.as_str())
                .filter(col("schema_key").eq(target_key))
                .filter(col("deleted_at").is_null())
                .order_by(col("id").desc())
                .limit(limit)
                .get::<Record>()
                .await?;
            let mut options = Vec::with_capacity(rows.len());
            for row in &rows {
                let Some(id) = row.0.get("id").and_then(Value::as_i64) else {
                    continue;
                };
                let payload = match row.0.get("payload") {
                    Some(Value::String(raw)) => serde_json::from_str::<Map<String, Value>>(raw).unwrap_or_default(),
                    Some(Value::Object(map)) => map.clone(),
                    _ => Map::new(),
                };
                let label = payload
                    .get(title_field)
                    .and_then(|v| match v {
                        Value::String(s) if !s.is_empty() => Some(s.clone()),
                        Value::Number(n) => Some(n.to_string()),
                        _ => None,
                    })
                    .unwrap_or_else(|| format!("#{id}"));
                options.push(json!({ "value": id.to_string(), "label": label }));
            }
            return Ok(options);
        }

        if target == "table" {
            let table = obj.get("table").and_then(Value::as_str).unwrap_or("");
            let title_col = obj.get("title_column").and_then(Value::as_str).unwrap_or("");
            let value_col = obj.get("value_column").and_then(Value::as_str).unwrap_or("id");
            let valid_ident = |s: &str| {
                let mut chars = s.chars();
                chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                    && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
            };
            if !valid_ident(table) || !valid_ident(title_col) || !valid_ident(value_col) {
                return Ok(Vec::new());
            }
            let rows = laravel::db::table(table)
                .select([value_col, title_col])
                .limit(limit)
                .get::<Record>()
                .await?;
            let mut options = Vec::with_capacity(rows.len());
            for row in &rows {
                let Some(val) = row.0.get(value_col).filter(|v| !v.is_null()) else {
                    continue;
                };
                let val_str = value_as_string(val);
                let label = row
                    .0
                    .get(title_col)
                    .filter(|v| !v.is_null())
                    .map(value_as_string)
                    .unwrap_or_else(|| format!("#{val_str}"));
                options.push(json!({ "value": val_str, "label": label }));
            }
            return Ok(options);
        }

        Ok(Vec::new())
    }

    fn hydrate_row(row: &Record, soft_deletes: bool, schema: Option<&SchemaRecord>) -> Value {
        let mut out = match row.0.get("payload") {
            Some(Value::String(raw)) => serde_json::from_str::<Map<String, Value>>(raw).unwrap_or_default(),
            Some(Value::Object(map)) => map.clone(),
            _ => Map::new(),
        };

        let stored_version = row.0.get("schema_version").and_then(Value::as_u64).unwrap_or(1) as u32;
        if let Some(s) = schema {
            if stored_version < s.version {
                DeclarativeLogic::upcast_payload(&s.schema, &mut out, stored_version);
            }
            DeclarativeLogic::apply_computed_fields(&s.schema, &mut out);
        }

        let hidden_actions = schema
            .map(|s| DeclarativeLogic::hidden_workflow_actions(&s.schema, &out))
            .unwrap_or_default();

        let trashed = soft_deletes && row.0.get("deleted_at").is_some_and(|v| !v.is_null());
        if let Some(id) = row.0.get("id") {
            out.insert("id".to_owned(), id.clone());
        }
        if let Some(ver) = row.0.get("schema_version") {
            out.insert("_schema_version".to_owned(), ver.clone());
        }
        if let Some(ca) = row.0.get("created_at") {
            out.insert("created_at".to_owned(), ca.clone());
        }
        if let Some(ua) = row.0.get("updated_at") {
            out.insert("updated_at".to_owned(), ua.clone());
        }
        if let Some(da) = row.0.get("deleted_at") {
            out.insert("deleted_at".to_owned(), da.clone());
        }
        out.insert("_hiddenActions".to_owned(), json!(hidden_actions));
        out.insert(
            "_can".to_owned(),
            json!({
                "trashed": trashed,
                "view": true,
                "edit": !trashed,
                "delete": !trashed,
                "restore": trashed && soft_deletes,
                "forceDelete": trashed && soft_deletes,
            }),
        );

        Value::Object(out)
    }
}

struct IndexRow {
    field_path: String,
    val_string: String,
    val_number: Option<f64>,
    val_date: Option<String>,
}

fn build_index_rows(schema: &SchemaRecord, payload: &Map<String, Value>) -> Vec<IndexRow> {
    let mut rows = Vec::new();
    for (path, kind) in SchemaValidatorNormalizer::indexed_fields(&schema.schema) {
        let Some(val) = payload.get(&path) else {
            continue;
        };
        if val.is_null() || val.is_array() || val.is_object() {
            continue;
        }
        let val_string = value_as_string(val);
        let val_number = val.as_f64();
        let val_date = if kind == "date" || kind == "date_time" {
            Some(val_string.clone())
        } else {
            None
        };
        rows.push(IndexRow {
            field_path: path,
            val_string,
            val_number,
            val_date,
        });
    }
    rows
}

async fn write_index_rows(indexes_table: &str, record_id: i64, schema_key: &str, rows: &[IndexRow]) -> Result<()> {
    laravel::db::table(indexes_table)
        .filter(col("record_id").eq(record_id))
        .delete()
        .await?;

    for row in rows {
        let mut values = Values::new()
            .set("record_id", record_id)
            .set("schema_key", schema_key)
            .set("field_path", row.field_path.as_str())
            .set("val_string", row.val_string.as_str());

        if let Some(num) = row.val_number {
            values = values.set("val_number", num);
        }
        if let Some(date) = row.val_date.as_deref() {
            values = values.set("val_date", date);
        }

        laravel::db::table(indexes_table).insert(values).await?;
    }

    Ok(())
}

fn intersect_ids(target: &mut Option<HashSet<i64>>, found: HashSet<i64>) {
    match target {
        Some(existing) => existing.retain(|id| found.contains(id)),
        None => *target = Some(found),
    }
}

fn empty_page(per_page: u64) -> Value {
    json!({
        "data": [],
        "current_page": 1,
        "last_page": 1,
        "per_page": per_page,
        "from": Value::Null,
        "to": Value::Null,
        "total": 0,
        "links": [],
    })
}

fn searchable_columns(schema: &Value) -> Vec<String> {
    schema
        .get("table")
        .and_then(|t| t.get("columns"))
        .and_then(Value::as_array)
        .map(|cols| {
            cols.iter()
                .filter_map(|c| {
                    let obj = c.as_object()?;
                    if obj.get("searchable").and_then(Value::as_bool).unwrap_or(false) {
                        obj.get("name").and_then(Value::as_str).map(str::to_owned)
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn sortable_columns(schema: &Value) -> Vec<String> {
    schema
        .get("table")
        .and_then(|t| t.get("columns"))
        .and_then(Value::as_array)
        .map(|cols| {
            cols.iter()
                .filter_map(|c| {
                    let obj = c.as_object()?;
                    if obj.get("sortable").and_then(Value::as_bool).unwrap_or(false) {
                        obj.get("name").and_then(Value::as_str).map(str::to_owned)
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Resolves published dynamic modules stored in [`SchemaEngine`] for a [`Panel`].
pub struct DynamicModuleResolver;

impl DynamicModuleResolver {
    /// Resolve the URL slug for a [`SchemaRecord`].
    pub fn slug_for(record: &SchemaRecord) -> String {
        if let Some(slug) = record
            .schema
            .get("resource")
            .and_then(|r| r.get("slug"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            return slug.to_owned();
        }
        record.key.rsplit('.').next().unwrap_or("").to_owned()
    }

    /// Return all published dynamic schemas belonging to `panel` that are not shadowed
    /// by a traditional code-defined [`Resource`](crate::Resource).
    pub async fn for_panel(engine: &SchemaEngine, panel: &Panel) -> Result<Vec<SchemaRecord>> {
        if !panel.has_dynamic_modules() {
            return Ok(Vec::new());
        }
        let mut modules = Vec::new();
        for record in engine.all(None).await? {
            if record.status != "published" {
                continue;
            }
            let target_panel = record.schema.get("panel").and_then(Value::as_str).unwrap_or(panel.id());
            if target_panel != panel.id() {
                continue;
            }
            let slug = Self::slug_for(&record);
            if slug.is_empty() || panel.resource(&slug).is_some() {
                continue;
            }
            modules.push(record);
        }
        Ok(modules)
    }

    /// Find a single published dynamic module for `panel` by URL `slug`.
    pub async fn find_by_slug(engine: &SchemaEngine, panel: &Panel, slug: &str) -> Result<Option<SchemaRecord>> {
        for record in Self::for_panel(engine, panel).await? {
            if Self::slug_for(&record) == slug {
                return Ok(Some(record));
            }
        }
        Ok(None)
    }
}

pub(crate) fn schema_soft_deletes(schema: &SchemaRecord) -> bool {
    schema
        .schema
        .get("resource")
        .and_then(|r| r.get("softDeletes"))
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

pub(crate) fn schema_label(schema: &SchemaRecord) -> String {
    schema
        .schema
        .get("resource")
        .and_then(|r| r.get("label"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| crate::headline(&DynamicModuleResolver::slug_for(schema)))
}

pub(crate) fn schema_plural_label(schema: &SchemaRecord) -> String {
    schema
        .schema
        .get("resource")
        .and_then(|r| r.get("pluralLabel"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| schema_label(schema))
}

pub(crate) fn schema_navigation_icon(schema: &SchemaRecord) -> String {
    schema
        .schema
        .get("resource")
        .and_then(|r| r.get("navigationIcon"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("rectangle-stack")
        .to_owned()
}

pub(crate) fn schema_navigation_group(schema: &SchemaRecord) -> Option<String> {
    schema
        .schema
        .get("resource")
        .and_then(|r| r.get("navigationGroup"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub(crate) fn schema_navigation_sort(schema: &SchemaRecord) -> i32 {
    schema
        .schema
        .get("resource")
        .and_then(|r| r.get("navigationSort"))
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
}

fn dynamic_resource_props(panel: &Panel, schema: &SchemaRecord, trashed: bool) -> Value {
    let slug = DynamicModuleResolver::slug_for(schema);
    let soft_deletes = schema_soft_deletes(schema);
    let simple = schema
        .schema
        .get("resource")
        .and_then(|r| r.get("simple"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    json!({
        "slug": slug,
        "label": schema_label(schema),
        "pluralLabel": schema_plural_label(schema),
        "primaryKey": "id",
        "url": panel.url(&[&slug]),
        "canView": true,
        "canCreate": true,
        "canReorder": false,
        "canRestore": trashed && soft_deletes,
        "canForceDelete": trashed && soft_deletes,
        "trashed": trashed,
        "softDeletes": soft_deletes,
        "canEdit": !trashed,
        "canDelete": !trashed,
        "simple": simple,
        "breadcrumbs": [],
    })
}

fn dynamic_table_schema(panel: &Panel, locale: &str, schema: &SchemaRecord, soft_deletes: bool) -> Value {
    let mut table = schema
        .schema
        .get("table")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let mut filters = table
        .get("filters")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let has_trashed = filters
        .iter()
        .any(|f| f.get("name").and_then(Value::as_str) == Some("trashed"));
    if soft_deletes && !has_trashed {
        filters.push(json!({
            "name": "trashed",
            "column": "deleted_at",
            "label": panel.translate(locale, "Trashed records", &[]),
            "type": "select",
            "placeholder": panel.translate(locale, "Without trashed records", &[]),
            "options": [
                { "value": "with", "label": panel.translate(locale, "With trashed records", &[]) },
                { "value": "only", "label": panel.translate(locale, "Only trashed records", &[]) },
            ],
        }));
    }

    table.entry("columns").or_insert_with(|| json!([]));
    table.insert("filters".to_owned(), Value::Array(filters));
    table.entry("searchable").or_insert_with(|| json!(true));
    table.entry("perPageOptions").or_insert_with(|| json!([10, 25, 50]));
    table.entry("bulkDelete").or_insert_with(|| json!(true));
    table.entry("striped").or_insert_with(|| json!(false));
    table.entry("exportable").or_insert_with(|| json!(false));
    let wf_actions = DeclarativeLogic::workflow_action_schemas(&schema.schema);
    table.insert("actions".to_owned(), Value::Array(wf_actions));
    table.entry("bulkActions").or_insert_with(|| json!([]));
    table.entry("headerActions").or_insert_with(|| json!([]));
    Value::Object(table)
}

fn dynamic_record_title(schema: &SchemaRecord, record: &Value) -> Option<String> {
    let attr = schema
        .schema
        .get("resource")
        .and_then(|r| r.get("recordTitleAttribute"))
        .and_then(Value::as_str)?;
    let val = record.get(attr)?;
    match val {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

fn mirror_form_to_infolist(form: &Value) -> Value {
    let columns = form.get("columns").and_then(Value::as_u64).unwrap_or(1);
    let fields = form
        .get("fields")
        .and_then(Value::as_array)
        .map(|items| mirror_nodes(items))
        .unwrap_or_default();
    json!({
        "columns": columns,
        "fields": fields,
    })
}

fn mirror_nodes(nodes: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for node in nodes {
        let Some(obj) = node.as_object() else {
            continue;
        };
        let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("text");
        if LAYOUT_KINDS.contains(&kind) {
            let mut cloned = obj.clone();
            if let Some(children) = obj.get("schema").and_then(Value::as_array) {
                cloned.insert("schema".to_owned(), Value::Array(mirror_nodes(children)));
            }
            out.push(Value::Object(cloned));
            continue;
        }
        if kind == "password" || kind == "hidden" {
            continue;
        }
        let name = obj.get("name").and_then(Value::as_str).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let label = obj
            .get("label")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| crate::headline(name));
        let format = match kind {
            "toggle" | "checkbox" => json!({ "type": "boolean" }),
            "date" => json!({ "type": "date" }),
            "date_time" => json!({ "type": "date_time" }),
            "number" | "slider" => json!({ "type": "number" }),
            "color_picker" => json!({ "type": "color" }),
            _ => json!({ "type": "text" }),
        };
        out.push(json!({
            "kind": "entry",
            "name": name,
            "label": label,
            "columnSpan": obj.get("columnSpan").cloned().unwrap_or_else(|| json!(1)),
            "format": format,
        }));
    }
    out
}

pub(crate) async fn render_index(
    panel: &Panel,
    schema: &SchemaRecord,
    query: &ListQuery,
    request: &Request,
) -> Result<Page> {
    let viewer = panel.viewer(request).await?;
    let slug = DynamicModuleResolver::slug_for(schema);
    let soft_deletes = schema_soft_deletes(schema);
    let trashed = soft_deletes && query.filters.get("trashed").map(String::as_str) == Some("only");

    let sort = query.sort.clone().unwrap_or_else(|| "id".to_owned());
    let descending = query.direction.as_deref().unwrap_or("desc") == "desc";
    let per_page = query.per_page.unwrap_or(10).max(1);
    let page = query.page.unwrap_or(1).max(1);

    let store = DynamicRecordStore::new(panel.schema_engine());
    let records = store
        .paginate(
            schema,
            &DynamicQuery {
                search: query.search.clone(),
                sort: Some(sort.clone()),
                descending,
                per_page,
                page,
                filters: query.filters.clone(),
            },
        )
        .await?;

    let table = dynamic_table_schema(panel, viewer.locale(), schema, soft_deletes);
    Ok(inertia::render(
        "PolyPanel/ListRecords",
        props! {
            panel => panel.shell(Some(&slug), &viewer).await?,
            resource => dynamic_resource_props(panel, schema, trashed),
            subNavigation => Value::Null,
            table,
            indicators => json!([]),
            records,
            summaries => json!({}),
            createForm => Value::Null,
            query => json!({
                "search": query.search,
                "sort": sort,
                "direction": if descending { "desc" } else { "asc" },
                "perPage": per_page,
                "filters": query.filters,
                "columnSearch": query.column_search,
                "group": Value::Null,
                "groupDirection": "asc",
            }),
        },
    ))
}

async fn hydrate_form_fields(store: &DynamicRecordStore, fields: &mut [Value]) -> Result<()> {
    for field in fields {
        let Some(obj) = field.as_object_mut() else {
            continue;
        };
        if let Some(children) = obj.get_mut("schema").and_then(Value::as_array_mut) {
            Box::pin(hydrate_form_fields(store, children)).await?;
        }
        if let Some(relation) = obj.get("relation").cloned().filter(Value::is_object) {
            let options = store.resolve_relation_options(&relation, 200).await?;
            obj.insert("options".to_owned(), Value::Array(options));
        }
    }
    Ok(())
}

async fn hydrate_form_relations(store: &DynamicRecordStore, mut form: Value) -> Result<Value> {
    if let Some(fields) = form.get_mut("fields").and_then(Value::as_array_mut) {
        hydrate_form_fields(store, fields).await?;
    }
    Ok(form)
}

pub(crate) async fn render_create(panel: &Panel, schema: &SchemaRecord, request: &Request) -> Result<Response> {
    let viewer = panel.viewer(request).await?;
    let slug = DynamicModuleResolver::slug_for(schema);
    let store = DynamicRecordStore::new(panel.schema_engine());
    let raw_form = schema
        .schema
        .get("form")
        .cloned()
        .unwrap_or_else(|| json!({ "columns": 1, "fields": [] }));
    let form = hydrate_form_relations(&store, raw_form).await?;
    let defaults = SchemaValidatorNormalizer::defaults(&schema.schema);

    Ok(inertia::render(
        "PolyPanel/CreateRecord",
        props! {
            panel => panel.shell(Some(&slug), &viewer).await?,
            resource => dynamic_resource_props(panel, schema, false),
            subNavigation => Value::Null,
            form,
            record => defaults,
        },
    )
    .into_response())
}

pub(crate) async fn handle_store(panel: &Panel, schema: &SchemaRecord, request: &Request) -> Result<Response> {
    let viewer = panel.viewer(request).await?;
    let slug = DynamicModuleResolver::slug_for(schema);
    let input: Map<String, Value> = request.parse()?;
    let payload = SchemaValidatorNormalizer::validate_and_normalize(schema, &input, false, None)?;
    let store = DynamicRecordStore::new(panel.schema_engine());
    store.create(schema, &payload, None, None, None).await?;

    notify(say(panel, &viewer, ":label created.", &schema_label(schema), None))?;
    Ok(Redirect::to(panel.url(&[&slug])).into_response())
}

pub(crate) async fn render_view(panel: &Panel, schema: &SchemaRecord, id: &str, request: &Request) -> Result<Page> {
    let viewer = panel.viewer(request).await?;
    let slug = DynamicModuleResolver::slug_for(schema);
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());
    let record = store.find_with_schema(schema, record_id, true).await?.or_abort(404)?;
    let trashed = record
        .get("_can")
        .and_then(|c| c.get("trashed"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let infolist = match schema.schema.get("infolist") {
        Some(existing) if existing.is_object() => existing.clone(),
        _ => mirror_form_to_infolist(
            schema
                .schema
                .get("form")
                .unwrap_or(&json!({ "columns": 1, "fields": [] })),
        ),
    };
    let title = dynamic_record_title(schema, &record);
    let actions = DeclarativeLogic::workflow_action_schemas(&schema.schema);
    let hidden_actions = record.get("_hiddenActions").cloned().unwrap_or_else(|| json!([]));

    Ok(inertia::render(
        "PolyPanel/ViewRecord",
        props! {
            panel => panel.shell(Some(&slug), &viewer).await?,
            resource => dynamic_resource_props(panel, schema, trashed),
            subNavigation => Value::Null,
            relationGroups => json!([]),
            infolist,
            actions,
            hiddenActions => hidden_actions,
            record,
            recordTitle => title,
            recordUrl => panel.url(&[&slug, id]),
            relationManagers => json!([]),
        },
    ))
}

pub(crate) async fn render_edit(panel: &Panel, schema: &SchemaRecord, id: &str, request: &Request) -> Result<Response> {
    let viewer = panel.viewer(request).await?;
    let slug = DynamicModuleResolver::slug_for(schema);
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());
    let mut record = store.find_with_schema(schema, record_id, false).await?.or_abort(404)?;

    if let Some(obj) = record.as_object_mut() {
        for field in SchemaValidatorNormalizer::flatten_form_fields(&schema.schema) {
            if field.get("kind").and_then(Value::as_str) == Some("password")
                && let Some(name) = field.get("name").and_then(Value::as_str)
            {
                obj.insert(name.to_owned(), Value::String(String::new()));
            }
        }
    }

    let raw_form = schema
        .schema
        .get("form")
        .cloned()
        .unwrap_or_else(|| json!({ "columns": 1, "fields": [] }));
    let form = hydrate_form_relations(&store, raw_form).await?;
    let title = dynamic_record_title(schema, &record);

    Ok(inertia::render(
        "PolyPanel/EditRecord",
        props! {
            panel => panel.shell(Some(&slug), &viewer).await?,
            resource => dynamic_resource_props(panel, schema, false),
            subNavigation => Value::Null,
            relationGroups => json!([]),
            form,
            record,
            recordTitle => title,
            recordUrl => panel.url(&[&slug, id]),
            relationManagers => json!([]),
        },
    )
    .into_response())
}

pub(crate) async fn handle_update(
    panel: &Panel,
    schema: &SchemaRecord,
    id: &str,
    request: &Request,
) -> Result<Response> {
    let viewer = panel.viewer(request).await?;
    let slug = DynamicModuleResolver::slug_for(schema);
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());
    let existing = store.find_with_schema(schema, record_id, false).await?.or_abort(404)?;

    let input: Map<String, Value> = request.parse()?;
    let payload = SchemaValidatorNormalizer::validate_and_normalize(schema, &input, true, existing.as_object())?;
    store.update(schema, record_id, &payload).await?.or_abort(404)?;

    notify(say(panel, &viewer, ":label saved.", &schema_label(schema), None))?;
    Ok(Redirect::to(panel.url(&[&slug])).into_response())
}

pub(crate) async fn handle_run_action(
    panel: &Panel,
    schema: &SchemaRecord,
    scope: &str,
    action_name: &str,
    request: &Request,
) -> Result<Response> {
    if scope != "record" {
        return Err(laravel::abort(404));
    }
    let viewer = panel.viewer(request).await?;
    let slug = DynamicModuleResolver::slug_for(schema);
    let data: Map<String, Value> = request.parse()?;
    let record_id = data
        .get("_record")
        .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .ok_or_else(|| laravel::abort(422))?;

    let store = DynamicRecordStore::new(panel.schema_engine());
    let record = store.find_with_schema(schema, record_id, false).await?.or_abort(404)?;
    let mut clean_payload = record.as_object().cloned().unwrap_or_default();
    for meta in [
        "id",
        "_schema_version",
        "created_at",
        "updated_at",
        "deleted_at",
        "_can",
        "_hiddenActions",
    ] {
        clean_payload.remove(meta);
    }

    let (next_payload, label) = match DeclarativeLogic::apply_transition(&schema.schema, &clean_payload, action_name) {
        Ok(res) => res,
        Err(_) => return Err(laravel::abort(422)),
    };

    store.update(schema, record_id, &next_payload).await?.or_abort(404)?;
    let _ = viewer;
    notify(format!("{label} completed."))?;
    Ok(Redirect::to(panel.url(&[&slug])).into_response())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicRemoval {
    Delete,
    Restore,
    ForceDelete,
}

pub(crate) async fn handle_remove_one(
    panel: &Panel,
    schema: &SchemaRecord,
    id: &str,
    request: &Request,
    removal: DynamicRemoval,
) -> Result<Redirect> {
    let soft_deletes = schema_soft_deletes(schema);
    if removal != DynamicRemoval::Delete && !soft_deletes {
        return Err(laravel::abort(404));
    }
    let viewer = panel.viewer(request).await?;
    let slug = DynamicModuleResolver::slug_for(schema);
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());

    let ok = match removal {
        DynamicRemoval::Delete => store.delete(&schema.key, record_id, soft_deletes).await?,
        DynamicRemoval::Restore => store.restore(&schema.key, record_id).await?,
        DynamicRemoval::ForceDelete => store.force_delete(&schema.key, record_id).await?,
    };
    if !ok {
        return Err(laravel::abort(404));
    }

    let msg = match removal {
        DynamicRemoval::Delete => ":label deleted.",
        DynamicRemoval::Restore => ":label restored.",
        DynamicRemoval::ForceDelete => ":label deleted for good.",
    };
    notify(say(panel, &viewer, msg, &schema_label(schema), None))?;
    Ok(match removal {
        DynamicRemoval::Restore => Redirect::back(),
        _ => Redirect::to(panel.url(&[&slug])),
    })
}

pub(crate) async fn handle_remove_many(
    panel: &Panel,
    schema: &SchemaRecord,
    raw_ids: &[Value],
    request: &Request,
    removal: DynamicRemoval,
) -> Result<Redirect> {
    let soft_deletes = schema_soft_deletes(schema);
    if removal != DynamicRemoval::Delete && !soft_deletes {
        return Err(laravel::abort(404));
    }
    let viewer = panel.viewer(request).await?;
    let slug = DynamicModuleResolver::slug_for(schema);
    let ids: Vec<i64> = raw_ids
        .iter()
        .filter_map(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .collect();
    let store = DynamicRecordStore::new(panel.schema_engine());

    let count = match removal {
        DynamicRemoval::Delete => store.bulk_delete(&schema.key, &ids, soft_deletes).await?,
        DynamicRemoval::Restore => store.bulk_restore(&schema.key, &ids).await?,
        DynamicRemoval::ForceDelete => store.bulk_force_delete(&schema.key, &ids).await?,
    };

    let msg = match removal {
        DynamicRemoval::Delete => "Deleted :count :label.",
        DynamicRemoval::Restore => "Restored :count :label.",
        DynamicRemoval::ForceDelete => "Deleted :count :label for good.",
    };
    let label = if count == 1 {
        schema_label(schema)
    } else {
        schema_plural_label(schema)
    };
    notify(say(panel, &viewer, msg, &label, Some(count)))?;
    Ok(Redirect::to(panel.url(&[&slug])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_schema() -> SchemaRecord {
        SchemaRecord {
            key: "admin.supplier-evaluations".to_owned(),
            version: 1,
            hash: "abc".to_owned(),
            source: "builder".to_owned(),
            status: "published".to_owned(),
            schema: json!({
                "form": {
                    "columns": 2,
                    "fields": [
                        {"name": "supplier_name", "kind": "text", "required": true, "indexed": true},
                        {"name": "quality_score", "kind": "number", "required": true, "min": 0, "max": 100},
                        {
                            "name": "status",
                            "kind": "select",
                            "required": true,
                            "default": "pending",
                            "options": [
                                {"value": "pending", "label": "Pending"},
                                {"value": "approved", "label": "Approved"},
                                {"value": "rejected", "label": "Rejected"}
                            ]
                        },
                        {
                            "name": "rejection_reason",
                            "kind": "textarea",
                            "required": true,
                            "visibleWhen": {"field": "status", "values": ["rejected"], "filled": false, "negate": false}
                        }
                    ]
                },
                "table": {
                    "columns": [
                        {"name": "supplier_name", "searchable": true, "sortable": true},
                        {"name": "quality_score", "searchable": false, "sortable": true}
                    ],
                    "filters": [
                        {"name": "status", "column": "status", "type": "select"}
                    ]
                }
            }),
        }
    }

    #[test]
    fn validator_strips_unknown_fields_enforces_conditions_and_normalizes_types() {
        let schema = sample_schema();

        // Missing rejection_reason when status=rejected and score > 100 fails.
        let mut bad = Map::new();
        bad.insert("supplier_name".into(), json!("Bad Corp"));
        bad.insert("quality_score".into(), json!(150));
        bad.insert("status".into(), json!("rejected"));
        let err = SchemaValidatorNormalizer::validate_and_normalize(&schema, &bad, false, None).unwrap_err();
        let invalid = err
            .downcast_ref::<InvalidInput>()
            .expect("returns structured InvalidInput validation errors");
        assert!(invalid.errors().contains_key("quality_score"));
        assert!(invalid.errors().contains_key("rejection_reason"));

        // Valid input strips unknown keys, skips hidden rejection_reason, and normalizes "95" -> 95.
        let mut good = Map::new();
        good.insert("supplier_name".into(), json!("Acme Roasters"));
        good.insert("quality_score".into(), json!("95"));
        good.insert("status".into(), json!("approved"));
        good.insert("injected_hack".into(), json!("strip_me"));

        let normalized = SchemaValidatorNormalizer::validate_and_normalize(&schema, &good, false, None).unwrap();
        assert_eq!(normalized.get("supplier_name"), Some(&json!("Acme Roasters")));
        assert_eq!(normalized.get("quality_score"), Some(&json!(95)));
        assert!(!normalized.contains_key("injected_hack"));
        assert!(!normalized.contains_key("rejection_reason"));
    }

    #[test]
    fn extracts_defaults_and_indexed_fields() {
        let schema = sample_schema();
        let defaults = SchemaValidatorNormalizer::defaults(&schema.schema);
        assert_eq!(defaults.get("status"), Some(&json!("pending")));

        let indexed = SchemaValidatorNormalizer::indexed_fields(&schema.schema);
        let names: Vec<&str> = indexed.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(names, vec!["quality_score", "status", "supplier_name"]);
    }
}
