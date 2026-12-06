//! Has one layouts: a form layout whose fields live in one related row, as a product's
//! `product_seo` row holds its meta title and description.

use laravel::db::{Value as DbValue, col};
use serde_json::{Map, Value};

use crate::forms::{Field, Form};
use crate::record::{self, Record};

/// The related table a has one layout's fields are saved to, and its column that points to the
/// record.
#[derive(Clone, Debug)]
pub(crate) struct HasOneSpec {
    pub(crate) table: String,
    pub(crate) foreign_key: Option<String>,
}

impl HasOneSpec {
    /// The key column, for a form over `owner_table`: by default its singular name and `_id`.
    pub(crate) fn foreign_key(&self, owner_table: &str) -> String {
        self.foreign_key
            .clone()
            .unwrap_or_else(|| format!("{}_id", crate::singular(owner_table)))
    }
}

/// The form's has one relationships, each with the fields saved to it.
fn groups<'a>(fields: impl Iterator<Item = &'a Field>) -> Vec<(&'a HasOneSpec, Vec<&'a Field>)> {
    let mut groups: Vec<(&HasOneSpec, Vec<&Field>)> = Vec::new();
    for field in fields {
        let Some(spec) = &field.has_one else {
            continue;
        };
        match groups.iter_mut().find(|(known, _)| known.table == spec.table) {
            Some((_, fields)) => fields.push(field),
            None => groups.push((spec, vec![field])),
        }
    }
    groups
}

/// Put the related rows' values in `record`, keyed by their fields' names: nulls when the record
/// has no related row yet.
pub(crate) async fn load(
    form: &Form,
    owner_table: &str,
    key: DbValue<'static>,
    record: &mut Map<String, Value>,
) -> laravel::Result<()> {
    for (spec, fields) in groups(form.fields().into_iter()) {
        let names: Vec<&str> = fields.iter().map(|field| field.name()).collect();
        let mut related = record::table(&spec.table)
            .select(names.clone())
            .filter(col(spec.foreign_key(owner_table)).eq(key.clone()))
            .first::<Record>()
            .await?
            .unwrap_or_default();
        record::decode_json(
            &mut related,
            fields.iter().filter(|field| field.is_json()).map(|field| field.name()),
        );
        for name in names {
            record.insert(name.to_owned(), related.0.remove(name).unwrap_or(Value::Null));
        }
    }
    Ok(())
}

/// Write the submitted values of each has one layout to its related row, creating the row when
/// the record has none. A layout none of whose fields were submitted is left as it is.
pub(crate) async fn save(
    form: &Form,
    editing: bool,
    owner_table: &str,
    key: DbValue<'static>,
    input: &Map<String, Value>,
) -> laravel::Result<()> {
    for (spec, fields) in groups(form.visible(editing)) {
        let submitted: Vec<&Field> = fields
            .into_iter()
            .filter(|field| field.dehydrated && (!editing || input.contains_key(field.name())))
            .collect();
        if submitted.is_empty() {
            continue;
        }
        let foreign_key = spec.foreign_key(owner_table);
        let values = record::cast_values(submitted.into_iter(), input, editing).await?;
        let owned = record::table(&spec.table).filter(col(foreign_key.clone()).eq(key.clone()));
        if owned.clone().exists().await? {
            owned.update(values).await?;
        } else {
            record::table(&spec.table)
                .insert(crate::tenancy::owned(
                    values.set(foreign_key.as_str(), key.clone()),
                    &spec.table,
                ))
                .await?;
        }
    }
    Ok(())
}

/// Delete the related rows of records that are deleted for good.
pub(crate) async fn delete_all(form: &Form, owner_table: &str, keys: &[DbValue<'static>]) -> laravel::Result<()> {
    if keys.is_empty() {
        return Ok(());
    }
    for (spec, _) in groups(form.fields().into_iter()) {
        record::table(&spec.table)
            .filter(col(spec.foreign_key(owner_table)).is_in(keys.to_vec()))
            .delete()
            .await?;
    }
    Ok(())
}
