//! Relationships between a resource's table and other tables.

use laravel::db::col;
use laravel::validation::{DatabaseRules as _, Rule};

use crate::forms::SelectOption;
use crate::record::{self, Record};

/// A `belongs to` relationship: this table holds a foreign key to another table's row, as
/// `products.category_id` points at `categories.id`. Name it in [`Resource::relations`](crate::Resource::relations)
/// so table columns can read `category.name`.
#[derive(Clone, Debug)]
pub struct BelongsTo {
    pub(crate) name: String,
    pub(crate) table: String,
    pub(crate) foreign_key: String,
    pub(crate) owner_key: String,
}

impl BelongsTo {
    /// `BelongsTo::make("category", "categories")` joins `categories` on `category_id = categories.id`.
    pub fn make(name: impl Into<String>, table: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            foreign_key: format!("{name}_id"),
            name,
            table: table.into(),
            owner_key: "id".into(),
        }
    }

    #[must_use]
    pub fn foreign_key(mut self, column: impl Into<String>) -> Self {
        self.foreign_key = column.into();
        self
    }

    #[must_use]
    pub fn owner_key(mut self, column: impl Into<String>) -> Self {
        self.owner_key = column.into();
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Where a select field or filter loads its options from: `title` labels each row of `table`, and
/// `key` is the value stored.
#[derive(Clone, Debug)]
pub struct OptionsSource {
    pub(crate) table: String,
    pub(crate) title: String,
    pub(crate) key: String,
    pub(crate) numeric_keys: bool,
    /// The column whose value an option must share with the field the select depends on.
    pub(crate) parent: Option<String>,
}

impl OptionsSource {
    pub(crate) fn new(table: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            table: table.into(),
            title: title.into(),
            key: "id".into(),
            numeric_keys: true,
            parent: None,
        }
    }

    pub(crate) async fn load(&self) -> laravel::Result<Vec<SelectOption>> {
        self.search("", None, None).await
    }

    /// Up to 50 options whose title contains `term`, or all with an empty term up to 1000: only
    /// those under `parent`, when given, and only those keyed `keys`, when given.
    pub(crate) async fn search(
        &self,
        term: &str,
        parent: Option<&str>,
        keys: Option<&[String]>,
    ) -> laravel::Result<Vec<SelectOption>> {
        let mut columns = vec![self.key.as_str(), self.title.as_str()];
        columns.extend(self.parent.as_deref());
        let mut query = record::table(&self.table)
            .select(columns)
            .order_by(col(self.title.clone()).asc())
            .limit(if term.trim().is_empty() && keys.is_none() {
                1000
            } else {
                50
            });
        if !term.trim().is_empty() {
            query = query.filter(col(self.title.clone()).contains(term.trim()));
        }
        if let (Some(column), Some(parent)) = (&self.parent, parent) {
            query = query.filter(col(column.clone()).eq(record::key_from_str(parent)));
        }
        if let Some(keys) = keys {
            let keys: Vec<_> = keys.iter().map(|key| record::key_from_str(key)).collect();
            query = query.filter(col(self.key.clone()).is_in(keys));
        }
        let rows = query.get::<Record>().await?;
        Ok(rows
            .into_iter()
            .map(|row| SelectOption {
                value: text(row.0.get(&self.key)),
                label: text(row.0.get(&self.title)),
                parent: self.parent.as_ref().map(|parent| text(row.0.get(parent))),
            })
            .collect())
    }

    /// A page of the rows whose title contains `term`, for a table select's modal: each row's key,
    /// title, and `columns`, and the number of pages.
    pub(crate) async fn table_page(
        &self,
        term: &str,
        parent: Option<&str>,
        columns: &[String],
        page: u64,
    ) -> laravel::Result<serde_json::Value> {
        const PER_PAGE: u64 = 10;
        let filtered = || {
            let mut query = record::table(&self.table);
            if !term.trim().is_empty() {
                query = query.filter(col(self.title.clone()).contains(term.trim()));
            }
            if let (Some(column), Some(parent)) = (&self.parent, parent) {
                query = query.filter(col(column.clone()).eq(record::key_from_str(parent)));
            }
            query
        };
        let total = filtered().count().await?;
        let last_page = total.div_ceil(PER_PAGE).max(1);
        let page = page.clamp(1, last_page);
        let mut selected = vec![self.key.as_str(), self.title.as_str()];
        selected.extend(
            columns
                .iter()
                .map(String::as_str)
                .filter(|column| *column != self.title),
        );
        let rows = filtered()
            .select(selected)
            .order_by(col(self.title.clone()).asc())
            .offset((page - 1) * PER_PAGE)
            .limit(PER_PAGE)
            .get::<Record>()
            .await?;
        let rows: Vec<serde_json::Value> = rows
            .into_iter()
            .map(|row| {
                let cells: serde_json::Map<String, serde_json::Value> = columns
                    .iter()
                    .map(|column| (column.clone(), row.0.get(column).cloned().unwrap_or_default()))
                    .collect();
                serde_json::json!({
                    "value": text(row.0.get(&self.key)),
                    "label": text(row.0.get(&self.title)),
                    "cells": cells,
                })
            })
            .collect();
        Ok(serde_json::json!({ "rows": rows, "page": page, "lastPage": last_page, "total": total }))
    }

    /// The rule that a value is one of the table's keys.
    pub(crate) fn exists_rule(&self) -> Rule {
        if self.numeric_keys {
            Rule::exists_in::<i64>(self.table.clone(), self.key.clone()).into()
        } else {
            Rule::exists_in::<String>(self.table.clone(), self.key.clone()).into()
        }
    }

    /// Whether the row keyed `value` has `parent` in the parent column. A missing row counts as
    /// belonging: the `exists` rule reports it.
    pub(crate) async fn belongs_to(
        &self,
        value: &serde_json::Value,
        parent: &serde_json::Value,
    ) -> laravel::Result<bool> {
        let Some(column) = &self.parent else { return Ok(true) };
        let found = record::table(&self.table)
            .select([self.key.as_str(), column.as_str()])
            .filter(col(self.key.clone()).eq(record::key_from_str(&text(Some(value)))))
            .first::<Record>()
            .await?;
        Ok(found.is_none_or(|row| text(row.0.get(column)) == text(Some(parent))))
    }
}

fn text(value: Option<&serde_json::Value>) -> String {
    match value {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(serde_json::Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}
