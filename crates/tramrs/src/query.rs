//! Building a resource's list query: joins for related columns, search, filters, and sorting.

use std::collections::HashMap;

use laravel::db::{Builder, Condition, Expr, col};
use serde_json::Value;

use crate::record::{self, Record};
use crate::relationships::BelongsTo;
use crate::resource::Resource;
use crate::tables::{FilterKind, Table};

/// A table column as the query sees it: either the resource's own column, or one read through a
/// relationship, as `category.name`.
pub(crate) struct ColumnRef {
    /// The qualified SQL column, such as `products.name` or `category.name`.
    pub sql: String,
    /// The alias a related column is selected under, which [`rename`] turns back into `name`.
    pub alias: Option<String>,
}

/// Resolves column names against a resource's table and relationships.
pub(crate) struct Columns {
    base: String,
    relations: Vec<BelongsTo>,
    joined: Vec<String>,
}

impl Columns {
    pub fn new(resource: &dyn Resource) -> Self {
        Self {
            base: resource.model_table().to_owned(),
            relations: resource.relations(),
            joined: Vec::new(),
        }
    }

    pub fn resolve(&mut self, name: &str) -> ColumnRef {
        if let Some((relation, attribute)) = name.split_once('.')
            && let Some(belongs_to) = self.relations.iter().find(|candidate| candidate.name == relation)
        {
            if !self.joined.contains(&belongs_to.name) {
                self.joined.push(belongs_to.name.clone());
            }
            return ColumnRef {
                sql: format!("{relation}.{attribute}"),
                alias: Some(format!("{relation}__{attribute}")),
            };
        }
        ColumnRef {
            sql: format!("{}.{name}", self.base),
            alias: None,
        }
    }

    pub fn expr(&mut self, name: &str) -> Expr {
        col(self.resolve(name).sql)
    }

    pub fn selection(&mut self, name: &str) -> String {
        let column = self.resolve(name);
        match column.alias {
            Some(alias) => format!("{} as {alias}", column.sql),
            None => column.sql,
        }
    }

    /// The base query with a left join for every relationship a resolved column used.
    pub fn from(&self) -> Builder {
        let mut builder = record::table(&self.base);
        for name in &self.joined {
            let relation = self
                .relations
                .iter()
                .find(|candidate| &candidate.name == name)
                .expect("joined relation exists");
            builder = builder.left_join(
                format!("{} as {}", relation.table, relation.name),
                col(format!("{}.{}", relation.name, relation.owner_key))
                    .eq(col(format!("{}.{}", self.base, relation.foreign_key))),
            );
        }
        builder
    }
}

/// Nest `category__name` columns as `{ "category": { "name": .. } }`, so the frontend reads
/// `category.name` as a path.
pub(crate) fn rename(record: &mut Record) {
    let aliased: Vec<String> = record.0.keys().filter(|key| key.contains("__")).cloned().collect();
    for key in aliased {
        let Some(value) = record.0.remove(&key) else {
            continue;
        };
        let (relation, attribute) = key.split_once("__").expect("aliased keys contain __");
        let entry = record
            .0
            .entry(relation.to_owned())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if let Value::Object(map) = entry {
            map.insert(attribute.to_owned(), value);
        }
    }
}

/// The filter that shows trashed records of a resource with soft deletes.
pub(crate) const TRASHED: &str = "trashed";

/// What the list page asked for.
pub(crate) struct ListRequest<'a> {
    pub search: &'a str,
    pub sort: Option<(String, bool)>,
    pub filters: &'a HashMap<String, String>,
}

/// A list query's parts before they become a [`Builder`].
pub(crate) struct Prepared {
    pub columns: Columns,
    pub selections: Vec<String>,
    pub conditions: Vec<Condition>,
    pub sort: (String, bool),
}

/// The list query for `table`, with every column selected and conditions applied, plus the sort
/// that was used.
pub(crate) fn build(resource: &dyn Resource, table: &Table, request: &ListRequest<'_>) -> (Builder, (String, bool)) {
    let Prepared {
        mut columns,
        selections,
        conditions,
        sort,
    } = prepare(resource, table, request);
    let order = columns.expr(&sort.0);
    let mut builder = columns.from().select(selections);
    for condition in conditions {
        builder = builder.filter(condition);
    }
    builder = builder.order_by(if sort.1 { order.desc() } else { order.asc() });
    (builder, sort)
}

/// The summaries of the table's summarized columns over every row the list request matches (not
/// only the current page), keyed by column name.
pub(crate) async fn summaries(
    resource: &dyn Resource,
    table: &Table,
    request: &ListRequest<'_>,
) -> laravel::Result<serde_json::Map<String, Value>> {
    let mut result = serde_json::Map::new();
    let summarized: Vec<_> = table
        .columns
        .iter()
        .filter(|column| !column.summaries.is_empty())
        .collect();
    if summarized.is_empty() {
        return Ok(result);
    }
    let Prepared {
        mut columns,
        conditions,
        ..
    } = prepare(resource, table, request);

    let mut selections = Vec::new();
    let mut names = Vec::new();
    for column in &summarized {
        for summary in &column.summaries {
            let alias = format!("tram_summary_{}", names.len());
            let expr = columns.expr(&column.name);
            selections.push(summary.kind.apply(expr).alias(alias.clone()));
            names.push((column.name.clone(), summary, alias));
        }
    }
    let mut builder = columns.from().select(selections);
    for condition in conditions {
        builder = builder.filter(condition);
    }
    let row = builder.first::<Record>().await?.unwrap_or_default();

    for (name, summary, alias) in names {
        let value = match row.0.get(&alias) {
            Some(Value::String(text)) => text
                .parse::<f64>()
                .map_or(Value::String(text.clone()), |number| serde_json::json!(number)),
            Some(value) => value.clone(),
            None => Value::Null,
        };
        let entry = result.entry(name).or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(list) = entry {
            list.push(serde_json::json!({ "label": summary.resolved_label(), "value": value }));
        }
    }
    Ok(result)
}

fn prepare(resource: &dyn Resource, table: &Table, request: &ListRequest<'_>) -> Prepared {
    let key = resource.primary_key().to_owned();
    let mut columns = Columns::new(resource);

    let mut selections = vec![columns.selection(&key)];
    let mut seen = vec![key.clone()];
    for column in &table.columns {
        for name in std::iter::once(column.name.as_str()).chain(column.extra_columns()) {
            if !seen.iter().any(|existing| existing == name) {
                seen.push(name.to_owned());
                selections.push(columns.selection(name));
            }
        }
    }

    if resource.soft_deletes() && !seen.iter().any(|name| name == "deleted_at") {
        selections.push(columns.selection("deleted_at"));
    }

    let mut conditions: Vec<Condition> = Vec::new();

    let search = request.search.trim();
    if !search.is_empty() {
        let names: Vec<&str> = table
            .columns
            .iter()
            .filter(|column| column.searchable)
            .map(|column| column.name.as_str())
            .collect();
        let matches = names
            .into_iter()
            .map(|name| columns.expr(name).contains(search))
            .reduce(|left, right| left | right);
        conditions.extend(matches);
    }

    for filter in &table.filters {
        let Some(value) = request.filters.get(&filter.name).filter(|value| !value.is_empty()) else {
            continue;
        };
        let column = columns.expr(&filter.column);
        conditions.push(match &filter.kind {
            FilterKind::Select { .. } => match record::key_value(&Value::String(value.clone())) {
                Some(key) if filter.has_relationship() => column.eq(key),
                _ => column.eq(value.clone()),
            },
            FilterKind::Ternary => column.eq(value == "true" || value == "1"),
        });
    }

    if resource.soft_deletes() {
        let deleted_at = columns.expr("deleted_at");
        match request.filters.get(TRASHED).map(String::as_str) {
            Some("with") => {}
            Some("only") => conditions.push(deleted_at.is_not_null()),
            _ => conditions.push(deleted_at.is_null()),
        }
    }

    let sort = request
        .sort
        .clone()
        .filter(|(name, _)| {
            table
                .columns
                .iter()
                .any(|column| column.sortable && &column.name == name)
                || table.reorder_column.as_ref() == Some(name)
        })
        .or_else(|| table.default_sort.clone())
        .unwrap_or_else(|| (key.clone(), true));
    Prepared {
        columns,
        selections,
        conditions,
        sort,
    }
}
