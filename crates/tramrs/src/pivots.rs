//! Many-to-many selects: a multiple relationship select whose choices live in a pivot table, as
//! `collection_product` links products to collections.

use laravel::db::{Value as DbValue, Values, col};
use serde_json::{Map, Value};

use crate::forms::{Field, Form};
use crate::record::{self, Record};

/// The pivot table that holds a many-to-many select's choices, and its two key columns.
#[derive(Clone, Debug)]
pub(crate) struct PivotSpec {
    pub(crate) table: String,
    /// The column that points to the form's record, as `product_id`.
    pub(crate) foreign_key: Option<String>,
    /// The column that points to the related row, as `collection_id`.
    pub(crate) related_key: Option<String>,
}

/// One pivot field's table and key columns, for a form over `owner_table`.
struct Pivot<'a> {
    field: &'a Field,
    table: &'a str,
    foreign_key: String,
    related_key: String,
}

fn pivots<'a>(fields: impl Iterator<Item = &'a Field>, owner_table: &str) -> Vec<Pivot<'a>> {
    fields
        .filter_map(|field| {
            let spec = field.pivot.as_ref()?;
            let related = field.relationship.as_ref()?;
            Some(Pivot {
                field,
                table: &spec.table,
                foreign_key: spec
                    .foreign_key
                    .clone()
                    .unwrap_or_else(|| format!("{}_id", crate::singular(owner_table))),
                related_key: spec
                    .related_key
                    .clone()
                    .unwrap_or_else(|| format!("{}_id", crate::singular(&related.table))),
            })
        })
        .collect()
}

/// Put each pivot field's related keys in `record`, keyed by the field's name, and the values of
/// the form's [has one](crate::has_one) layouts.
pub(crate) async fn load(
    form: &Form,
    owner_table: &str,
    key: DbValue<'static>,
    record: &mut Map<String, Value>,
) -> laravel::Result<()> {
    for pivot in pivots(form.fields().into_iter(), owner_table) {
        let rows = record::table(pivot.table)
            .select([pivot.related_key.as_str()])
            .filter(col(pivot.foreign_key.clone()).eq(key.clone()))
            .get::<Record>()
            .await?;
        let keys: Vec<Value> = rows
            .into_iter()
            .filter_map(|mut row| row.0.remove(&pivot.related_key))
            .map(|key| match key {
                // Keys compare as the options' values do: numbers stay numbers, unless the
                // select takes text keys.
                Value::Number(number) if !pivot.field.has_numeric_options() => Value::String(number.to_string()),
                other => other,
            })
            .collect();
        record.insert(pivot.field.name().to_owned(), Value::Array(keys));
    }
    crate::has_one::load(form, owner_table, key, record).await
}

/// Replace each submitted pivot field's rows for the record keyed `key` with the submitted keys.
/// A field the form didn't submit keeps its rows. Saves the form's has one layouts too.
pub(crate) async fn sync(
    form: &Form,
    editing: bool,
    owner_table: &str,
    key: DbValue<'static>,
    input: &Map<String, Value>,
) -> laravel::Result<()> {
    for pivot in pivots(form.visible(editing), owner_table) {
        let Some(submitted) = input.get(pivot.field.name()) else {
            continue;
        };
        let keys: Vec<DbValue<'static>> = match submitted {
            Value::Array(items) => items.iter().filter_map(record::key_value).collect(),
            _ => Vec::new(),
        };
        record::table(pivot.table)
            .filter(col(pivot.foreign_key.clone()).eq(key.clone()))
            .delete()
            .await?;
        let rows: Vec<Values> = keys
            .into_iter()
            .map(|related| {
                Values::new()
                    .set(pivot.foreign_key.as_str(), key.clone())
                    .set(pivot.related_key.as_str(), related)
            })
            .collect();
        if !rows.is_empty() {
            record::table(pivot.table).insert(rows).await?;
        }
    }
    crate::has_one::save(form, editing, owner_table, key, input).await
}

/// Delete the pivot rows and has one rows of records that are deleted for good.
pub(crate) async fn detach_all(form: &Form, owner_table: &str, keys: &[DbValue<'static>]) -> laravel::Result<()> {
    if keys.is_empty() {
        return Ok(());
    }
    for pivot in pivots(form.fields().into_iter(), owner_table) {
        record::table(pivot.table)
            .filter(col(pivot.foreign_key.clone()).is_in(keys.to_vec()))
            .delete()
            .await?;
    }
    crate::has_one::delete_all(form, owner_table, keys).await
}
