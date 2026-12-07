//! The [replicate action](crate::actions::Action::replicate): copy a record into a new one.

use std::collections::HashMap;

use laravel::db::{Value as DbValue, Values, col};
use serde_json::{Map, Value};

use crate::actions::Replica;
use crate::forms::Form;
use crate::record::{self, Record};
use crate::resource::Resource;
use crate::tables::Table;
use crate::{pivots, uploads};

/// Copy the record keyed `id` with the action form's `data` in place of its columns, and return
/// the copy's key.
pub(crate) async fn run(
    resource: &dyn Resource,
    replica: &Replica,
    id: &Value,
    data: Map<String, Value>,
) -> laravel::Result<Value> {
    let table = resource.model_table();
    let key = resource.primary_key();
    let lookup = record::key_value(id).ok_or_else(|| laravel::abort(404))?;
    // The row as stored, so each column is written back as it was read.
    let original = record::table(table)
        .filter(col(key).eq(lookup.clone()))
        .first::<Record>()
        .await?
        .ok_or_else(|| laravel::abort(404))?
        .0;

    let mut copy = original.clone();
    copy.remove(key);
    for column in &replica.excluded {
        copy.remove(column);
    }
    if resource.soft_deletes() {
        copy.remove("deleted_at");
    }
    let form = resource.form(Form::make());
    // Files the copy keeps get copies of their own, so deleting one record's file leaves the
    // other's in place: in its upload fields, and in those of its repeater items and blocks.
    let mut renamed = HashMap::new();
    for file in uploads::files(form.components(), &copy) {
        if data.contains_key(file.key.split('.').next().unwrap_or_default()) || renamed.contains_key(&file.path) {
            continue;
        }
        renamed.insert(file.path.clone(), copy_file(&file.disk, &file.path).await);
    }
    uploads::rename_files(form.components(), &mut copy, &renamed);
    copy.extend(data);
    if let Some(mutate) = &replica.mutate {
        mutate(&mut copy, &original);
    }

    let mut values = Values::new();
    for (column, value) in &copy {
        values = values.set(column, record::cast(value));
    }
    if resource.timestamps() {
        values = values.set("created_at", record::now()).set("updated_at", record::now());
    }
    if let Some(column) = resource.table(Table::make()).reorder_column {
        // The copy goes to the end of a reorderable table.
        let last = record::table(table)
            .select([col(column.clone()).max().alias("last")])
            .first::<Record>()
            .await?
            .and_then(|row| row.0.get("last").and_then(Value::as_i64))
            .unwrap_or(0);
        values = values.set(column.as_str(), last + 1);
    }
    let new_id = record::table(table)
        .insert_get_id(crate::tenancy::owned(values, table), key)
        .await?;

    // Many-to-many choices and has one records, read from the original and saved for the copy.
    // Only values the original has are written, as an edit writes only what it was sent, so an
    // original without a has one record gives a copy without one.
    let mut related = Map::new();
    pivots::load(&form, table, lookup, &mut related).await?;
    related.retain(|name, value| !value.is_null() && !replica.excluded.contains(name));
    pivots::sync(&form, true, table, DbValue::BigInteger(Some(new_id)), &related).await?;
    Ok(Value::from(new_id))
}

/// A copy of the file at `path` under a new name in the same folder, or `None` when it can't be
/// copied, such as when it's gone.
async fn copy_file(disk: &str, path: &str) -> Option<String> {
    let disk = laravel::storage::disk(disk).ok()?;
    let copy = copy_name(path, &laravel::str::random(40));
    disk.copy(path, &copy).await.ok()?;
    Some(copy)
}

/// `products/a.png` → `products/{name}.png`.
fn copy_name(path: &str, name: &str) -> String {
    let (folder, file) = path
        .rsplit_once('/')
        .map_or(("", path), |(folder, file)| (folder, file));
    let extension = file.rsplit_once('.').map(|(_, extension)| extension);
    let file = match extension {
        Some(extension) => format!("{name}.{extension}"),
        None => name.to_owned(),
    };
    if folder.is_empty() {
        file
    } else {
        format!("{folder}/{file}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_keep_their_folder_and_extension() {
        assert_eq!(copy_name("products/a.png", "xyz"), "products/xyz.png");
        assert_eq!(copy_name("a/b/c.tar.gz", "xyz"), "a/b/xyz.gz");
        assert_eq!(copy_name("readme", "xyz"), "xyz");
    }
}
