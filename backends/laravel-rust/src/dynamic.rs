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

use crate::auth::Viewer;
use crate::engine::{SchemaEngine, SchemaRecord};
use crate::handlers::{ListQuery, notify, say};
use crate::logic::{DeclarativeLogic, FieldRbac};
use crate::panel::Panel;
use crate::record::Record;

/// Table storing dynamic module records as versioned JSON payloads.
pub const RECORDS_TABLE: &str = "dynamic_records";

/// Table storing indexed scalar values extracted from `dynamic_records.payload`.
pub const INDEXES_TABLE: &str = "dynamic_record_indexes";

/// Table storing immutable audit trail entries for `dynamic_records` mutations.
pub const REVISIONS_TABLE: &str = "dynamic_record_revisions";

/// Actor metadata recorded alongside immutable revision rows.
#[derive(Debug, Clone, Default)]
pub struct RevisionActor {
    pub id: Option<String>,
    pub name: Option<String>,
}

impl RevisionActor {
    pub fn from_viewer(viewer: &Viewer) -> Option<Self> {
        if viewer.is_guest() {
            return None;
        }
        let id = viewer.id().and_then(|v| match v {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            other => Some(other.to_string()),
        });
        let name = viewer
            .name()
            .or_else(|| viewer.email())
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        Some(Self { id, name })
    }
}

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
        .await?;

    tx.schema()
        .create("dynamic_record_revisions", |table| {
            table.id();
            table.big_integer("record_id").index();
            table.string("schema_key").index();
            table.integer("schema_version").default(1);
            table.string("tenant_id").nullable().index();
            table.string("action").index();
            table.string("actor_id").nullable().index();
            table.string("actor_name").nullable();
            table.text("before_payload").nullable();
            table.text("after_payload").nullable();
            table.text("changed_fields");
            table.timestamp("created_at").nullable();
            table.index(["schema_key", "record_id"]);
        })
        .await
}

pub async fn rollback(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().drop_if_exists("dynamic_record_revisions").await?;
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

/// Unified CRUD and index-backed storage engine over `dynamic_records`,
/// `dynamic_record_indexes`, and immutable `dynamic_record_revisions`.
pub struct DynamicRecordStore {
    engine: Arc<SchemaEngine>,
    records_table: String,
    indexes_table: String,
    revisions_table: String,
}

impl DynamicRecordStore {
    pub fn new(engine: Arc<SchemaEngine>) -> Self {
        Self {
            engine,
            records_table: RECORDS_TABLE.to_owned(),
            indexes_table: INDEXES_TABLE.to_owned(),
            revisions_table: REVISIONS_TABLE.to_owned(),
        }
    }

    fn active_tenant_id(explicit: Option<&str>) -> Option<String> {
        if let Some(tid) = explicit {
            return Some(tid.to_owned());
        }
        crate::tenancy::current().and_then(|t| if t.is_single_database() { t.id_string() } else { None })
    }

    async fn has_revisions_table(&self) -> bool {
        match laravel::db::default_connection() {
            Ok(c) => c
                .schema()
                .columns(self.revisions_table.clone())
                .await
                .is_ok_and(|cols| !cols.is_empty()),
            Err(_) => false,
        }
    }

    fn decode_row_payload(row: &Record) -> Map<String, Value> {
        match row.0.get("payload") {
            Some(Value::String(raw)) => serde_json::from_str::<Map<String, Value>>(raw).unwrap_or_default(),
            Some(Value::Object(map)) => map.clone(),
            _ => Map::new(),
        }
    }

    fn row_tenant_id(row: &Record, fallback: Option<&str>) -> Option<String> {
        row.0
            .get("tenant_id")
            .and_then(|v| match v {
                Value::Null => None,
                Value::String(s) => Some(s.clone()),
                other => Some(other.to_string()),
            })
            .or_else(|| fallback.map(str::to_owned))
    }

    pub async fn create(
        &self,
        schema: &SchemaRecord,
        payload: &Map<String, Value>,
        tenant_id: Option<&str>,
        context: Option<&str>,
        meta: Option<&Value>,
    ) -> Result<Value> {
        self.create_with_actor(schema, payload, tenant_id, context, meta, None)
            .await
    }

    pub async fn create_with_actor(
        &self,
        schema: &SchemaRecord,
        payload: &Map<String, Value>,
        tenant_id: Option<&str>,
        context: Option<&str>,
        meta: Option<&Value>,
        actor: Option<&RevisionActor>,
    ) -> Result<Value> {
        let mut computed_payload = payload.clone();
        DeclarativeLogic::apply_computed_fields(&schema.schema, &mut computed_payload);
        let now = laravel::time::Timestamp::now().to_string();
        let encoded_payload = serde_json::to_string(&computed_payload)?;
        let encoded_meta = meta.map(serde_json::to_string).transpose()?;
        let records_table = self.records_table.clone();
        let indexes_table = self.indexes_table.clone();
        let revisions_table = self.revisions_table.clone();
        let write_revisions = self.has_revisions_table().await;
        let schema_key = schema.key.clone();
        let schema_version = i64::from(schema.version);
        let resolved_tenant = Self::active_tenant_id(tenant_id);
        let context = context.map(str::to_owned);
        let indexed_rows = build_index_rows(schema, &computed_payload);
        let actor_owned = actor.cloned();

        let id = laravel::db::transaction(async move |_tx| {
            let mut values = Values::new()
                .set("schema_key", schema_key.as_str())
                .set("schema_version", schema_version)
                .set("payload", encoded_payload)
                .set("created_at", now.as_str())
                .set("updated_at", now.as_str());

            if let Some(tid) = resolved_tenant.as_deref() {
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
            if write_revisions {
                write_revision_row(
                    &revisions_table,
                    id,
                    &schema_key,
                    schema_version,
                    resolved_tenant.as_deref(),
                    "created",
                    None,
                    Some(&computed_payload),
                    actor_owned.as_ref(),
                    &now,
                )
                .await?;
            }
            Ok(id)
        })
        .await?;

        self.find_with_schema(schema, id, false)
            .await?
            .ok_or_else(|| Error::msg("failed to reload created dynamic record"))
    }

    pub async fn update(&self, schema: &SchemaRecord, id: i64, payload: &Map<String, Value>) -> Result<Option<Value>> {
        self.update_with_actor(schema, id, payload, None, "updated").await
    }

    pub async fn update_with_actor(
        &self,
        schema: &SchemaRecord,
        id: i64,
        payload: &Map<String, Value>,
        actor: Option<&RevisionActor>,
        action: &str,
    ) -> Result<Option<Value>> {
        let tenant_id = Self::active_tenant_id(None);
        let mut existing_query = laravel::db::table(self.records_table.as_str())
            .filter(col("schema_key").eq(schema.key.as_str()))
            .filter(col("id").eq(id))
            .filter(col("deleted_at").is_null());
        if let Some(tid) = tenant_id.as_deref() {
            existing_query = existing_query.filter(col("tenant_id").eq(tid));
        }
        let Some(existing_row) = existing_query.first::<Record>().await? else {
            return Ok(None);
        };

        let before_payload = Self::decode_row_payload(&existing_row);
        let row_tenant = Self::row_tenant_id(&existing_row, tenant_id.as_deref());
        let mut computed_payload = payload.clone();
        DeclarativeLogic::apply_computed_fields(&schema.schema, &mut computed_payload);
        let now = laravel::time::Timestamp::now().to_string();
        let encoded_payload = serde_json::to_string(&computed_payload)?;
        let records_table = self.records_table.clone();
        let indexes_table = self.indexes_table.clone();
        let revisions_table = self.revisions_table.clone();
        let write_revisions = self.has_revisions_table().await;
        let schema_key = schema.key.clone();
        let schema_version = i64::from(schema.version);
        let indexed_rows = build_index_rows(schema, &computed_payload);
        let actor_owned = actor.cloned();
        let action_owned = action.to_owned();

        laravel::db::transaction(async move |_tx| {
            let mut upd = laravel::db::table(records_table.as_str())
                .filter(col("schema_key").eq(schema_key.as_str()))
                .filter(col("id").eq(id));
            if let Some(tid) = tenant_id.as_deref() {
                upd = upd.filter(col("tenant_id").eq(tid));
            }
            upd.update(
                Values::new()
                    .set("schema_version", schema_version)
                    .set("payload", encoded_payload)
                    .set("updated_at", now.as_str()),
            )
            .await?;

            write_index_rows(&indexes_table, id, &schema_key, &indexed_rows).await?;
            if write_revisions {
                write_revision_row(
                    &revisions_table,
                    id,
                    &schema_key,
                    schema_version,
                    row_tenant.as_deref(),
                    &action_owned,
                    Some(&before_payload),
                    Some(&computed_payload),
                    actor_owned.as_ref(),
                    &now,
                )
                .await?;
            }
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

        if let Some(tid) = Self::active_tenant_id(None) {
            query = query.filter(col("tenant_id").eq(tid));
        }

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

        if let Some(tid) = Self::active_tenant_id(None) {
            query = query.filter(col("tenant_id").eq(tid));
        }

        if !with_trashed {
            query = query.filter(col("deleted_at").is_null());
        }

        let Some(row) = query.first::<Record>().await? else {
            return Ok(None);
        };
        Ok(Some(Self::hydrate_row(&row, schema_soft_deletes(schema), Some(schema))))
    }

    pub async fn delete(&self, schema_key: &str, id: i64, soft_deletes: bool) -> Result<bool> {
        self.delete_with_actor(schema_key, id, soft_deletes, None).await
    }

    pub async fn delete_with_actor(
        &self,
        schema_key: &str,
        id: i64,
        soft_deletes: bool,
        actor: Option<&RevisionActor>,
    ) -> Result<bool> {
        if soft_deletes {
            let tenant_id = Self::active_tenant_id(None);
            let mut existing_q = laravel::db::table(self.records_table.as_str())
                .filter(col("schema_key").eq(schema_key))
                .filter(col("id").eq(id))
                .filter(col("deleted_at").is_null());
            if let Some(tid) = tenant_id.as_deref() {
                existing_q = existing_q.filter(col("tenant_id").eq(tid));
            }
            let Some(existing_row) = existing_q.first::<Record>().await? else {
                return Ok(false);
            };

            let before = Self::decode_row_payload(&existing_row);
            let row_tenant = Self::row_tenant_id(&existing_row, tenant_id.as_deref());
            let version = existing_row
                .0
                .get("schema_version")
                .and_then(Value::as_i64)
                .unwrap_or(1);
            let records_table = self.records_table.clone();
            let revisions_table = self.revisions_table.clone();
            let write_revisions = self.has_revisions_table().await;
            let schema_key_owned = schema_key.to_owned();
            let actor_owned = actor.cloned();
            let now = laravel::time::Timestamp::now().to_string();

            let affected = laravel::db::transaction(async move |_tx| {
                let mut q = laravel::db::table(records_table.as_str())
                    .filter(col("schema_key").eq(schema_key_owned.as_str()))
                    .filter(col("id").eq(id))
                    .filter(col("deleted_at").is_null());
                if let Some(tid) = tenant_id.as_deref() {
                    q = q.filter(col("tenant_id").eq(tid));
                }
                let affected = q.update(Values::new().set("deleted_at", now.as_str())).await?;
                if affected > 0 && write_revisions {
                    write_revision_row(
                        &revisions_table,
                        id,
                        &schema_key_owned,
                        version,
                        row_tenant.as_deref(),
                        "deleted",
                        Some(&before),
                        Some(&before),
                        actor_owned.as_ref(),
                        &now,
                    )
                    .await?;
                }
                Ok(affected)
            })
            .await?;

            return Ok(affected > 0);
        }

        self.force_delete_with_actor(schema_key, id, actor).await
    }

    pub async fn bulk_delete(&self, schema_key: &str, ids: &[i64], soft_deletes: bool) -> Result<u64> {
        self.bulk_delete_with_actor(schema_key, ids, soft_deletes, None).await
    }

    pub async fn bulk_delete_with_actor(
        &self,
        schema_key: &str,
        ids: &[i64],
        soft_deletes: bool,
        actor: Option<&RevisionActor>,
    ) -> Result<u64> {
        let mut count = 0u64;
        for &id in ids {
            if self.delete_with_actor(schema_key, id, soft_deletes, actor).await? {
                count += 1;
            }
        }
        Ok(count)
    }

    pub async fn restore(&self, schema_key: &str, id: i64) -> Result<bool> {
        self.restore_with_actor(schema_key, id, None).await
    }

    pub async fn restore_with_actor(&self, schema_key: &str, id: i64, actor: Option<&RevisionActor>) -> Result<bool> {
        let tenant_id = Self::active_tenant_id(None);
        let mut existing_q = laravel::db::table(self.records_table.as_str())
            .filter(col("schema_key").eq(schema_key))
            .filter(col("id").eq(id))
            .filter(col("deleted_at").is_not_null());
        if let Some(tid) = tenant_id.as_deref() {
            existing_q = existing_q.filter(col("tenant_id").eq(tid));
        }
        let Some(existing_row) = existing_q.first::<Record>().await? else {
            return Ok(false);
        };

        let payload = Self::decode_row_payload(&existing_row);
        let row_tenant = Self::row_tenant_id(&existing_row, tenant_id.as_deref());
        let version = existing_row
            .0
            .get("schema_version")
            .and_then(Value::as_i64)
            .unwrap_or(1);
        let records_table = self.records_table.clone();
        let revisions_table = self.revisions_table.clone();
        let write_revisions = self.has_revisions_table().await;
        let schema_key_owned = schema_key.to_owned();
        let actor_owned = actor.cloned();
        let now = laravel::time::Timestamp::now().to_string();

        let affected = laravel::db::transaction(async move |_tx| {
            let mut q = laravel::db::table(records_table.as_str())
                .filter(col("schema_key").eq(schema_key_owned.as_str()))
                .filter(col("id").eq(id))
                .filter(col("deleted_at").is_not_null());
            if let Some(tid) = tenant_id.as_deref() {
                q = q.filter(col("tenant_id").eq(tid));
            }
            let affected = q
                .update(
                    Values::new()
                        .set("deleted_at", Option::<String>::None)
                        .set("updated_at", now.as_str()),
                )
                .await?;
            if affected > 0 && write_revisions {
                write_revision_row(
                    &revisions_table,
                    id,
                    &schema_key_owned,
                    version,
                    row_tenant.as_deref(),
                    "restored",
                    Some(&payload),
                    Some(&payload),
                    actor_owned.as_ref(),
                    &now,
                )
                .await?;
            }
            Ok(affected)
        })
        .await?;

        Ok(affected > 0)
    }

    pub async fn bulk_restore(&self, schema_key: &str, ids: &[i64]) -> Result<u64> {
        self.bulk_restore_with_actor(schema_key, ids, None).await
    }

    pub async fn bulk_restore_with_actor(
        &self,
        schema_key: &str,
        ids: &[i64],
        actor: Option<&RevisionActor>,
    ) -> Result<u64> {
        let mut count = 0u64;
        for &id in ids {
            if self.restore_with_actor(schema_key, id, actor).await? {
                count += 1;
            }
        }
        Ok(count)
    }

    pub async fn force_delete(&self, schema_key: &str, id: i64) -> Result<bool> {
        self.force_delete_with_actor(schema_key, id, None).await
    }

    pub async fn force_delete_with_actor(
        &self,
        schema_key: &str,
        id: i64,
        actor: Option<&RevisionActor>,
    ) -> Result<bool> {
        let tenant_id = Self::active_tenant_id(None);
        let mut existing_q = laravel::db::table(self.records_table.as_str())
            .filter(col("schema_key").eq(schema_key))
            .filter(col("id").eq(id));
        if let Some(tid) = tenant_id.as_deref() {
            existing_q = existing_q.filter(col("tenant_id").eq(tid));
        }
        let Some(existing_row) = existing_q.first::<Record>().await? else {
            return Ok(false);
        };

        let before = Self::decode_row_payload(&existing_row);
        let row_tenant = Self::row_tenant_id(&existing_row, tenant_id.as_deref());
        let version = existing_row
            .0
            .get("schema_version")
            .and_then(Value::as_i64)
            .unwrap_or(1);
        let records_table = self.records_table.clone();
        let indexes_table = self.indexes_table.clone();
        let revisions_table = self.revisions_table.clone();
        let write_revisions = self.has_revisions_table().await;
        let schema_key_owned = schema_key.to_owned();
        let actor_owned = actor.cloned();
        let now = laravel::time::Timestamp::now().to_string();

        let affected = laravel::db::transaction(async move |_tx| {
            let mut del_q = laravel::db::table(records_table.as_str())
                .filter(col("schema_key").eq(schema_key_owned.as_str()))
                .filter(col("id").eq(id));
            if let Some(tid) = tenant_id.as_deref() {
                del_q = del_q.filter(col("tenant_id").eq(tid));
            }
            let affected = del_q.delete().await?;
            if affected > 0 {
                laravel::db::table(indexes_table.as_str())
                    .filter(col("record_id").eq(id))
                    .delete()
                    .await?;
                if write_revisions {
                    write_revision_row(
                        &revisions_table,
                        id,
                        &schema_key_owned,
                        version,
                        row_tenant.as_deref(),
                        "force_deleted",
                        Some(&before),
                        None,
                        actor_owned.as_ref(),
                        &now,
                    )
                    .await?;
                }
            }
            Ok(affected)
        })
        .await?;

        Ok(affected > 0)
    }

    pub async fn bulk_force_delete(&self, schema_key: &str, ids: &[i64]) -> Result<u64> {
        self.bulk_force_delete_with_actor(schema_key, ids, None).await
    }

    pub async fn bulk_force_delete_with_actor(
        &self,
        schema_key: &str,
        ids: &[i64],
        actor: Option<&RevisionActor>,
    ) -> Result<u64> {
        let mut count = 0u64;
        for &id in ids {
            if self.force_delete_with_actor(schema_key, id, actor).await? {
                count += 1;
            }
        }
        Ok(count)
    }

    /// Return immutable revision history for a dynamic record, newest first.
    pub async fn revisions(&self, schema_key: &str, record_id: i64) -> Result<Vec<Value>> {
        if !self.has_revisions_table().await {
            return Ok(Vec::new());
        }

        let mut query = laravel::db::table(self.revisions_table.as_str())
            .filter(col("schema_key").eq(schema_key))
            .filter(col("record_id").eq(record_id));
        if let Some(tid) = Self::active_tenant_id(None) {
            query = query.filter(col("tenant_id").eq(tid));
        }

        let rows = query.order_by(col("id").desc()).get::<Record>().await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in &rows {
            let before = match row.0.get("before_payload") {
                Some(Value::String(raw)) => serde_json::from_str::<Value>(raw).unwrap_or(Value::Null),
                Some(Value::Object(m)) => Value::Object(m.clone()),
                _ => Value::Null,
            };
            let after = match row.0.get("after_payload") {
                Some(Value::String(raw)) => serde_json::from_str::<Value>(raw).unwrap_or(Value::Null),
                Some(Value::Object(m)) => Value::Object(m.clone()),
                _ => Value::Null,
            };
            let changed = match row.0.get("changed_fields") {
                Some(Value::String(raw)) => serde_json::from_str::<Value>(raw).unwrap_or_else(|_| json!([])),
                Some(Value::Array(arr)) => Value::Array(arr.clone()),
                _ => json!([]),
            };
            out.push(json!({
                "id": row.0.get("id").cloned().unwrap_or(Value::Null),
                "record_id": row.0.get("record_id").cloned().unwrap_or_else(|| json!(record_id)),
                "schema_key": row.0.get("schema_key").cloned().unwrap_or_else(|| json!(schema_key)),
                "schema_version": row.0.get("schema_version").cloned().unwrap_or_else(|| json!(1)),
                "tenant_id": row.0.get("tenant_id").cloned().unwrap_or(Value::Null),
                "action": row.0.get("action").cloned().unwrap_or_else(|| json!("updated")),
                "actor_id": row.0.get("actor_id").cloned().unwrap_or(Value::Null),
                "actor_name": row.0.get("actor_name").cloned().unwrap_or(Value::Null),
                "before_payload": before,
                "after_payload": after,
                "changed_fields": changed,
                "created_at": row.0.get("created_at").cloned().unwrap_or(Value::Null),
            }));
        }
        Ok(out)
    }

    /// Revert a dynamic record to a historical revision snapshot inside a transaction,
    /// preserving fields that `roles` are not permitted to edit and appending a `reverted` revision.
    pub async fn restore_revision(
        &self,
        schema: &SchemaRecord,
        record_id: i64,
        revision_id: i64,
        roles: &[String],
        actor: Option<&RevisionActor>,
    ) -> Result<Option<Value>> {
        if !self.has_revisions_table().await {
            return Ok(None);
        }

        let tenant_id = Self::active_tenant_id(None);
        let mut rev_q = laravel::db::table(self.revisions_table.as_str())
            .filter(col("schema_key").eq(schema.key.as_str()))
            .filter(col("record_id").eq(record_id))
            .filter(col("id").eq(revision_id));
        if let Some(tid) = tenant_id.as_deref() {
            rev_q = rev_q.filter(col("tenant_id").eq(tid));
        }
        let Some(rev_row) = rev_q.first::<Record>().await? else {
            return Ok(None);
        };

        let parse_map = |val: Option<&Value>| -> Option<Map<String, Value>> {
            match val {
                Some(Value::String(raw)) => serde_json::from_str::<Map<String, Value>>(raw).ok(),
                Some(Value::Object(m)) => Some(m.clone()),
                _ => None,
            }
        };
        let Some(mut snapshot) =
            parse_map(rev_row.0.get("after_payload")).or_else(|| parse_map(rev_row.0.get("before_payload")))
        else {
            return Ok(None);
        };

        let mut rec_q = laravel::db::table(self.records_table.as_str())
            .filter(col("schema_key").eq(schema.key.as_str()))
            .filter(col("id").eq(record_id));
        if let Some(tid) = tenant_id.as_deref() {
            rec_q = rec_q.filter(col("tenant_id").eq(tid));
        }
        let Some(existing_row) = rec_q.first::<Record>().await? else {
            return Ok(None);
        };

        // Both payloads may predate field renames and defaults of later schema versions.
        let mut current_payload = Self::decode_row_payload(&existing_row);
        DeclarativeLogic::upcast_payload(&schema.schema, &mut snapshot, stored_version(&rev_row));
        DeclarativeLogic::upcast_payload(&schema.schema, &mut current_payload, stored_version(&existing_row));
        let row_tenant = Self::row_tenant_id(&existing_row, tenant_id.as_deref());
        FieldRbac::merge_protected_values(&schema.schema, &mut snapshot, Some(&current_payload), roles);
        DeclarativeLogic::apply_computed_fields(&schema.schema, &mut snapshot);

        let now = laravel::time::Timestamp::now().to_string();
        let encoded_payload = serde_json::to_string(&snapshot)?;
        let records_table = self.records_table.clone();
        let indexes_table = self.indexes_table.clone();
        let revisions_table = self.revisions_table.clone();
        let schema_key = schema.key.clone();
        let schema_version = i64::from(schema.version);
        let indexed_rows = build_index_rows(schema, &snapshot);
        let actor_owned = actor.cloned();

        laravel::db::transaction(async move |_tx| {
            let mut upd = laravel::db::table(records_table.as_str())
                .filter(col("schema_key").eq(schema_key.as_str()))
                .filter(col("id").eq(record_id));
            if let Some(tid) = tenant_id.as_deref() {
                upd = upd.filter(col("tenant_id").eq(tid));
            }
            upd.update(
                Values::new()
                    .set("schema_version", schema_version)
                    .set("payload", encoded_payload)
                    .set("deleted_at", Option::<String>::None)
                    .set("updated_at", now.as_str()),
            )
            .await?;

            write_index_rows(&indexes_table, record_id, &schema_key, &indexed_rows).await?;
            write_revision_row(
                &revisions_table,
                record_id,
                &schema_key,
                schema_version,
                row_tenant.as_deref(),
                "reverted",
                Some(&current_payload),
                Some(&snapshot),
                actor_owned.as_ref(),
                &now,
            )
            .await?;
            Ok(())
        })
        .await?;

        self.find_with_schema(schema, record_id, false).await
    }

    /// Paginate dynamic records with index-backed search, filtering, and sorting.
    pub async fn paginate(&self, schema: &SchemaRecord, query: &DynamicQuery) -> Result<Value> {
        let soft_deletes = schema_soft_deletes(schema);
        let per_page = query.per_page.max(1);
        let requested_page = query.page.max(1);
        let active_tid = Self::active_tenant_id(None);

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
            if let Some(tid) = active_tid.as_deref() {
                builder = builder.filter(col(format!("{prefix}tenant_id")).eq(tid));
            }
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

            let payload = Self::decode_row_payload(row);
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
            let mut query = laravel::db::table(self.records_table.as_str())
                .filter(col("schema_key").eq(target_key))
                .filter(col("deleted_at").is_null());
            if let Some(tid) = Self::active_tenant_id(None) {
                query = query.filter(col("tenant_id").eq(tid));
            }
            let rows = query.order_by(col("id").desc()).limit(limit).get::<Record>().await?;
            let mut options = Vec::with_capacity(rows.len());
            for row in &rows {
                let Some(id) = row.0.get("id").and_then(Value::as_i64) else {
                    continue;
                };
                let payload = Self::decode_row_payload(row);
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
            let mut query = laravel::db::table(table).select([value_col, title_col]);
            if let Some(tenant) = crate::tenancy::current()
                && tenant.owns_rows_of(table).await?
            {
                let (column, key) = tenant.ownership();
                query = query.filter(col(column).eq(key));
            }
            let rows = query.limit(limit).get::<Record>().await?;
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

fn compute_changed_fields(before: Option<&Map<String, Value>>, after: Option<&Map<String, Value>>) -> Vec<String> {
    let mut keys: Vec<String> = match (before, after) {
        (None, Some(a)) => a.keys().cloned().collect(),
        (Some(b), None) => b.keys().cloned().collect(),
        (Some(b), Some(a)) => {
            let mut all: HashSet<String> = b.keys().chain(a.keys()).cloned().collect();
            all.retain(|k| b.get(k) != a.get(k));
            all.into_iter().collect()
        }
        (None, None) => Vec::new(),
    };
    keys.sort();
    keys
}

#[allow(clippy::too_many_arguments)]
async fn write_revision_row(
    revisions_table: &str,
    record_id: i64,
    schema_key: &str,
    schema_version: i64,
    tenant_id: Option<&str>,
    action: &str,
    before: Option<&Map<String, Value>>,
    after: Option<&Map<String, Value>>,
    actor: Option<&RevisionActor>,
    now: &str,
) -> Result<()> {
    let changed = compute_changed_fields(before, after);
    let encoded_changed = serde_json::to_string(&changed)?;
    let encoded_before = before.map(serde_json::to_string).transpose()?;
    let encoded_after = after.map(serde_json::to_string).transpose()?;

    let mut values = Values::new()
        .set("record_id", record_id)
        .set("schema_key", schema_key)
        .set("schema_version", schema_version)
        .set("action", action)
        .set("changed_fields", encoded_changed)
        .set("created_at", now);

    if let Some(tid) = tenant_id {
        values = values.set("tenant_id", tid);
    }
    if let Some(act) = actor {
        if let Some(aid) = act.id.as_deref() {
            values = values.set("actor_id", aid);
        }
        if let Some(aname) = act.name.as_deref() {
            values = values.set("actor_name", aname);
        }
    }
    if let Some(b) = encoded_before {
        values = values.set("before_payload", b);
    }
    if let Some(a) = encoded_after {
        values = values.set("after_payload", a);
    }

    laravel::db::table(revisions_table).insert(values).await?;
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

/// The schema version a record or revision row was written with.
fn stored_version(row: &Record) -> u32 {
    row.0
        .get("schema_version")
        .and_then(Value::as_i64)
        .and_then(|version| u32::try_from(version).ok())
        .unwrap_or(1)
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

const META_KEYS: &[&str] = &[
    "id",
    "_schema_version",
    "created_at",
    "updated_at",
    "deleted_at",
    "_can",
    "_hiddenActions",
];

fn strip_meta(record: &Map<String, Value>) -> Map<String, Value> {
    let mut clean = record.clone();
    for meta in META_KEYS {
        clean.remove(*meta);
    }
    clean
}

pub(crate) async fn render_index(
    panel: &Panel,
    schema: &SchemaRecord,
    query: &ListQuery,
    request: &Request,
) -> Result<Page> {
    let viewer = panel.viewer(request).await?;
    let roles = viewer.roles();
    let slug = DynamicModuleResolver::slug_for(schema);
    let soft_deletes = schema_soft_deletes(schema);
    let trashed = soft_deletes && query.filters.get("trashed").map(String::as_str) == Some("only");

    // Searching, sorting, or filtering by a hidden field would reveal its values, so the query only
    // knows the columns and filters this viewer can see.
    let read_schema = FieldRbac::schema_for_read(schema, roles);
    let sort = query
        .sort
        .clone()
        .filter(|sort| {
            matches!(sort.as_str(), "created_at" | "updated_at") || sortable_columns(&read_schema.schema).contains(sort)
        })
        .unwrap_or_else(|| "id".to_owned());
    let filter_names: HashSet<&str> = read_schema
        .schema
        .pointer("/table/filters")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|filter| filter.get("name").and_then(Value::as_str))
        .chain(["trashed"])
        .collect();
    let mut filters = query.filters.clone();
    filters.retain(|name, _| filter_names.contains(name.as_str()));
    let descending = query.direction.as_deref().unwrap_or("desc") == "desc";
    let per_page = query.per_page.unwrap_or(10).max(1);
    let page = query.page.unwrap_or(1).max(1);

    let store = DynamicRecordStore::new(panel.schema_engine());
    let mut records = store
        .paginate(
            &read_schema,
            &DynamicQuery {
                search: query.search.clone(),
                sort: Some(sort.clone()),
                descending,
                per_page,
                page,
                filters: filters.clone(),
            },
        )
        .await?;

    if let Some(rows) = records.get_mut("data").and_then(Value::as_array_mut) {
        for row in rows.iter_mut() {
            let taken = std::mem::replace(row, Value::Null);
            *row = FieldRbac::redact_record(&schema.schema, taken, roles);
        }
    }

    let table = FieldRbac::filter_table(
        dynamic_table_schema(panel, viewer.locale(), schema, soft_deletes),
        &schema.schema,
        roles,
    );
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
                "filters": filters,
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
    let roles = viewer.roles();
    let slug = DynamicModuleResolver::slug_for(schema);
    let store = DynamicRecordStore::new(panel.schema_engine());
    let raw_form = schema
        .schema
        .get("form")
        .cloned()
        .unwrap_or_else(|| json!({ "columns": 1, "fields": [] }));
    let form = FieldRbac::filter_form(hydrate_form_relations(&store, raw_form).await?, roles);
    let defaults = FieldRbac::redact_record(
        &schema.schema,
        Value::Object(SchemaValidatorNormalizer::defaults(&schema.schema)),
        roles,
    );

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
    let roles = viewer.roles();
    let actor = RevisionActor::from_viewer(&viewer);
    let slug = DynamicModuleResolver::slug_for(schema);
    let input: Map<String, Value> = request.parse()?;
    let write_schema = FieldRbac::schema_for_write(schema, roles);
    let mut payload = SchemaValidatorNormalizer::validate_and_normalize(&write_schema, &input, false, None)?;
    FieldRbac::merge_protected_values(&schema.schema, &mut payload, None, roles);

    let store = DynamicRecordStore::new(panel.schema_engine());
    store
        .create_with_actor(schema, &payload, None, None, None, actor.as_ref())
        .await?;

    notify(say(panel, &viewer, ":label created.", &schema_label(schema), None))?;
    Ok(Redirect::to(panel.url(&[&slug])).into_response())
}

pub(crate) async fn render_view(panel: &Panel, schema: &SchemaRecord, id: &str, request: &Request) -> Result<Page> {
    let viewer = panel.viewer(request).await?;
    let roles = viewer.roles();
    let slug = DynamicModuleResolver::slug_for(schema);
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());
    let raw_record = store.find_with_schema(schema, record_id, true).await?.or_abort(404)?;
    let trashed = raw_record
        .get("_can")
        .and_then(|c| c.get("trashed"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let raw_infolist = match schema.schema.get("infolist") {
        Some(existing) if existing.is_object() => existing.clone(),
        _ => mirror_form_to_infolist(
            schema
                .schema
                .get("form")
                .unwrap_or(&json!({ "columns": 1, "fields": [] })),
        ),
    };
    let infolist = FieldRbac::filter_infolist(raw_infolist, &schema.schema, roles);
    let hidden_actions = raw_record.get("_hiddenActions").cloned().unwrap_or_else(|| json!([]));
    let record = FieldRbac::redact_record(&schema.schema, raw_record, roles);
    let title = dynamic_record_title(schema, &record);
    let actions = DeclarativeLogic::workflow_action_schemas(&schema.schema);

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
    let roles = viewer.roles();
    let slug = DynamicModuleResolver::slug_for(schema);
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());
    let mut raw_record = store.find_with_schema(schema, record_id, false).await?.or_abort(404)?;

    if let Some(obj) = raw_record.as_object_mut() {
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
    let form = FieldRbac::filter_form(hydrate_form_relations(&store, raw_form).await?, roles);
    let record = FieldRbac::redact_record(&schema.schema, raw_record, roles);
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
    let roles = viewer.roles();
    let actor = RevisionActor::from_viewer(&viewer);
    let slug = DynamicModuleResolver::slug_for(schema);
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());
    let existing = store.find_with_schema(schema, record_id, false).await?.or_abort(404)?;
    let clean_existing = existing.as_object().map(strip_meta).unwrap_or_default();

    let input: Map<String, Value> = request.parse()?;
    let write_schema = FieldRbac::schema_for_write(schema, roles);
    let mut payload =
        SchemaValidatorNormalizer::validate_and_normalize(&write_schema, &input, true, Some(&clean_existing))?;
    FieldRbac::merge_protected_values(&schema.schema, &mut payload, Some(&clean_existing), roles);

    store
        .update_with_actor(schema, record_id, &payload, actor.as_ref(), "updated")
        .await?
        .or_abort(404)?;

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
    let actor = RevisionActor::from_viewer(&viewer);
    let slug = DynamicModuleResolver::slug_for(schema);
    let data: Map<String, Value> = request.parse()?;
    let record_id = data
        .get("_record")
        .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .ok_or_else(|| laravel::abort(422))?;

    let store = DynamicRecordStore::new(panel.schema_engine());
    let record = store.find_with_schema(schema, record_id, false).await?.or_abort(404)?;
    let clean_payload = record.as_object().map(strip_meta).unwrap_or_default();

    let (next_payload, label) = match DeclarativeLogic::apply_transition(&schema.schema, &clean_payload, action_name) {
        Ok(res) => res,
        Err(_) => return Err(laravel::abort(422)),
    };

    let clean_action = if action_name.starts_with("workflow:") {
        action_name.to_owned()
    } else {
        format!("workflow:{action_name}")
    };
    store
        .update_with_actor(schema, record_id, &next_payload, actor.as_ref(), &clean_action)
        .await?
        .or_abort(404)?;
    notify(format!("{label} completed."))?;
    Ok(Redirect::to(panel.url(&[&slug])).into_response())
}

pub(crate) async fn handle_revisions(
    panel: &Panel,
    schema: &SchemaRecord,
    id: &str,
    request: &Request,
) -> Result<Json<Value>> {
    let viewer = panel.viewer(request).await?;
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());
    let _record = store.find_with_schema(schema, record_id, true).await?.or_abort(404)?;
    let revisions = FieldRbac::redact_revisions(
        &schema.schema,
        store.revisions(&schema.key, record_id).await?,
        viewer.roles(),
    );

    Ok(Json(json!({
        "record_id": record_id,
        "schema_key": schema.key,
        "revisions": revisions,
    })))
}

pub(crate) async fn handle_restore_revision(
    panel: &Panel,
    schema: &SchemaRecord,
    id: &str,
    revision_id: &str,
    request: &Request,
) -> Result<Response> {
    let viewer = panel.viewer(request).await?;
    let actor = RevisionActor::from_viewer(&viewer);
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let rev_id: i64 = revision_id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());

    let restored = store
        .restore_revision(schema, record_id, rev_id, viewer.roles(), actor.as_ref())
        .await?
        .or_abort(404)?;

    let wants_json = request
        .headers()
        .get("accept")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.contains("application/json"))
        && request.headers().get("x-inertia").is_none();

    if wants_json {
        let redacted = FieldRbac::redact_record(&schema.schema, restored, viewer.roles());
        return Ok(Json(json!({
            "ok": true,
            "record": redacted,
        }))
        .into_response());
    }

    let slug = DynamicModuleResolver::slug_for(schema);
    notify(format!("{} reverted to revision #{rev_id}.", schema_label(schema)))?;
    Ok(Redirect::to(panel.url(&[&slug, id])).into_response())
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
    let actor = RevisionActor::from_viewer(&viewer);
    let slug = DynamicModuleResolver::slug_for(schema);
    let record_id: i64 = id.parse().map_err(|_| laravel::abort(404))?;
    let store = DynamicRecordStore::new(panel.schema_engine());

    let ok = match removal {
        DynamicRemoval::Delete => {
            store
                .delete_with_actor(&schema.key, record_id, soft_deletes, actor.as_ref())
                .await?
        }
        DynamicRemoval::Restore => store.restore_with_actor(&schema.key, record_id, actor.as_ref()).await?,
        DynamicRemoval::ForceDelete => {
            store
                .force_delete_with_actor(&schema.key, record_id, actor.as_ref())
                .await?
        }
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
    let actor = RevisionActor::from_viewer(&viewer);
    let slug = DynamicModuleResolver::slug_for(schema);
    let ids: Vec<i64> = raw_ids
        .iter()
        .filter_map(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .collect();
    let store = DynamicRecordStore::new(panel.schema_engine());

    let count = match removal {
        DynamicRemoval::Delete => {
            store
                .bulk_delete_with_actor(&schema.key, &ids, soft_deletes, actor.as_ref())
                .await?
        }
        DynamicRemoval::Restore => store.bulk_restore_with_actor(&schema.key, &ids, actor.as_ref()).await?,
        DynamicRemoval::ForceDelete => {
            store
                .bulk_force_delete_with_actor(&schema.key, &ids, actor.as_ref())
                .await?
        }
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
