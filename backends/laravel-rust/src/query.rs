//! Building a resource's list query: joins for related columns, search, filters, and sorting.

use std::collections::HashMap;

use laravel::db::{Builder, Condition, Expr, col};
use serde_json::Value;

use crate::record::{self, Record};
use crate::relationships::BelongsTo;
use crate::resource::Resource;
use crate::tables::{FilterKind, FilterQuery, Table, is_date};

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
    /// What each column's own search box holds, by column name.
    pub column_search: &'a HashMap<String, String>,
    /// The column the rows are grouped by, one of the table's groups, and whether descending.
    pub group: Option<(String, bool)>,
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
    // Rows of a group stay together: order by the group first.
    let group = request
        .group
        .as_ref()
        .map(|(name, descending)| (columns.expr(name), *descending));
    let mut builder = columns.from().select(selections);
    for condition in conditions {
        builder = builder.filter(condition);
    }
    if let Some((expr, descending)) = group {
        builder = builder.order_by(if descending { expr.desc() } else { expr.asc() });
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
            let alias = format!("polypanel_summary_{}", names.len());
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

    if let Some((name, _)) = &request.group
        && !seen.iter().any(|existing| existing == name)
    {
        seen.push(name.clone());
        selections.push(columns.selection(name));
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

    // Each column's own search box, for the columns that have one.
    for column in table.columns.iter().filter(|column| column.searchable_individually) {
        if let Some(term) = request
            .column_search
            .get(&column.name)
            .map(|term| term.trim())
            .filter(|term| !term.is_empty())
        {
            conditions.push(columns.expr(&column.name).contains(term));
        }
    }

    for filter in &table.filters {
        if let FilterKind::QueryBuilder { .. } = &filter.kind {
            if let Some(value) = request.filters.get(&filter.name)
                && let Some(condition) =
                    crate::query_builder::condition(filter, value, &mut |name: &str| columns.expr(name))
            {
                conditions.push(condition);
            }
            continue;
        }
        if matches!(filter.kind, FilterKind::Form) {
            let data = filter.data(request.filters, resource.model_table());
            if data.is_empty() {
                continue;
            }
            match &filter.query {
                Some(FilterQuery::DateRange) => {
                    let column = columns.expr(&filter.column);
                    if let Some(from) = data.str("from").filter(|text| is_date(text)) {
                        conditions.push(column.clone().ge(from.to_owned()));
                    }
                    // The whole last day, for date-time columns too.
                    if let Some(until) = data.str("until").filter(|text| is_date(text)) {
                        conditions.push(column.le(format!("{until} 23:59:59")));
                    }
                }
                Some(FilterQuery::Custom(query)) => conditions.extend(query(&data)),
                None => {}
            }
            continue;
        }
        let Some(value) = request.filters.get(&filter.name).filter(|value| !value.is_empty()) else {
            continue;
        };
        let column = columns.expr(&filter.column);
        conditions.push(match &filter.kind {
            FilterKind::Select { multiple: true, .. } => {
                let keys: Vec<laravel::db::Value<'static>> = filter
                    .values(value)
                    .into_iter()
                    .map(|value| match record::key_value(&Value::String(value.clone())) {
                        Some(key) if filter.has_relationship() => key,
                        _ => laravel::db::Value::Text(Some(value.into())),
                    })
                    .collect();
                if keys.is_empty() {
                    continue;
                }
                column.is_in(keys)
            }
            FilterKind::Select { .. } => match record::key_value(&Value::String(value.clone())) {
                Some(key) if filter.has_relationship() => column.eq(key),
                _ => column.eq(value.clone()),
            },
            FilterKind::Ternary => column.eq(value == "true" || value == "1"),
            FilterKind::Form | FilterKind::QueryBuilder { .. } => unreachable!("applied above"),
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

/// One chip over the table for an active filter: its text, and the `filters` keys that removing
/// it clears.
#[derive(serde::Serialize)]
pub(crate) struct Indicator {
    pub label: String,
    pub remove: Vec<String>,
}

/// Turns text and its `:placeholder` replacements into the viewer's language.
pub(crate) type Translate<'a> = &'a dyn Fn(&str, &[(&str, &str)]) -> String;

/// The chips of the active filters, from the table's filter schema (`schema`, with options
/// loaded and the trashed filter added) and the request's `filters`. `translate` turns PolyPanel's
/// and the app's text into the viewer's language.
pub(crate) fn indicators(
    table: &Table,
    schema: &[Value],
    filters: &HashMap<String, String>,
    model_table: &str,
    translate: Translate,
) -> Vec<Indicator> {
    let mut chips = Vec::new();
    for filter in schema {
        let name = filter["name"].as_str().unwrap_or_default();
        let label = translate(filter["label"].as_str().unwrap_or_default(), &[]);
        match filter["type"].as_str() {
            Some("select") | Some("ternary") => {
                let Some(value) = filters.get(name).filter(|value| !value.is_empty()) else {
                    continue;
                };
                let shown = if filter["type"] == "ternary" {
                    translate(if value == "true" || value == "1" { "Yes" } else { "No" }, &[])
                } else {
                    let label_of = |value: &str| {
                        filter["options"]
                            .as_array()
                            .and_then(|options| options.iter().find(|option| option["value"].as_str() == Some(value)))
                            .and_then(|option| option["label"].as_str())
                            .map_or_else(|| value.to_owned(), |text| translate(text, &[]))
                    };
                    match table.filters.iter().find(|candidate| candidate.name == name) {
                        Some(definition) => definition
                            .values(value)
                            .iter()
                            .map(|value| label_of(value))
                            .collect::<Vec<_>>()
                            .join(", "),
                        None => label_of(value),
                    }
                };
                chips.push(Indicator {
                    label: translate(":label: :value", &[("label", &label), ("value", &shown)]),
                    remove: vec![name.to_owned()],
                });
            }
            Some("query_builder") => {
                let (Some(value), Some(definition)) = (
                    filters.get(name).filter(|value| !value.is_empty()),
                    table.filters.iter().find(|candidate| candidate.name == name),
                ) else {
                    continue;
                };
                let count = crate::query_builder::count(definition, value);
                if count == 0 {
                    continue;
                }
                chips.push(Indicator {
                    label: translate(
                        if count == 1 {
                            ":label: 1 rule"
                        } else {
                            ":label: :count rules"
                        },
                        &[("label", &label), ("count", &count.to_string())],
                    ),
                    remove: vec![name.to_owned()],
                });
            }
            Some("form") => {
                let Some(definition) = table.filters.iter().find(|candidate| candidate.name == name) else {
                    continue;
                };
                let data = definition.data(filters, model_table);
                if data.is_empty() {
                    continue;
                }
                let keys: Vec<String> = data.values.keys().map(|field| format!("{name}.{field}")).collect();
                if let Some(indicate) = &definition.indicate {
                    for text in indicate.call(&data) {
                        chips.push(Indicator {
                            label: text,
                            remove: keys.clone(),
                        });
                    }
                    continue;
                }
                let fields = crate::forms::Form::make().schema(definition.form.clone());
                for field in fields.visible(false) {
                    let Some(value) = data.str(field.name()) else {
                        continue;
                    };
                    let text = match (&definition.query, field.name()) {
                        (Some(FilterQuery::DateRange), "from") => {
                            translate(":label from :date", &[("label", &label), ("date", value)])
                        }
                        (Some(FilterQuery::DateRange), "until") => {
                            translate(":label until :date", &[("label", &label), ("date", value)])
                        }
                        _ => translate(
                            ":label: :value",
                            &[("label", &translate(&field.resolved_label(), &[])), ("value", value)],
                        ),
                    };
                    chips.push(Indicator {
                        label: text,
                        remove: vec![format!("{name}.{}", field.name())],
                    });
                }
            }
            _ => {}
        }
    }
    chips
}
