//! The panel's pages: a dashboard, then list, create, and edit pages for each resource.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::db::{Condition, Value as DbValue, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::forms::{FieldKind, Form};
use crate::panel::Panel;
use crate::record::{self, Record};
use crate::resource::Resource;
use crate::tables::{FilterKind, Table};

#[laravel::query]
#[derive(serde::Serialize)]
pub struct ListQuery {
    #[default]
    search: String,
    sort: Option<String>,
    direction: Option<String>,
    per_page: Option<u64>,
    #[default]
    filters: HashMap<String, String>,
}

#[laravel::input]
pub struct BulkSelection {
    ids: Vec<Value>,
}

fn find(panel: &Panel, slug: &str) -> laravel::Result<Arc<dyn Resource>> {
    panel.resource(slug).cloned().or_abort(404)
}

fn resource_props(panel: &Panel, resource: &dyn Resource) -> Value {
    let slug = resource.slug();
    json!({
        "slug": slug,
        "label": resource.model_label(),
        "pluralLabel": resource.plural_model_label(),
        "primaryKey": resource.primary_key(),
        "url": panel.url(&[&slug]),
        "canCreate": resource.can_create(),
        "canEdit": resource.can_edit(),
        "canDelete": resource.can_delete(),
    })
}

fn notify(message: impl Into<String>) -> laravel::Result<()> {
    inertia::flash(
        "frs",
        json!({ "type": "success", "message": message.into() }),
    )
}

/// `GET /{panel}`: the dashboard with the panel's stat widgets.
pub async fn dashboard(panel: Inject<Panel>) -> laravel::Result<Page> {
    let mut stats = Vec::with_capacity(panel.widgets().len());
    for stat in panel.widgets() {
        stats.push(stat.resolve().await?);
    }

    Ok(inertia::render(
        "Frs/Dashboard",
        props! {
            panel => panel.shell(None),
            stats,
        },
    ))
}

/// `GET /{panel}/{resource}`: a searchable, sortable, filterable, paginated table.
pub async fn index(
    panel: Inject<Panel>,
    Params(slug): Params<String>,
    Query(query): Query<ListQuery>,
) -> laravel::Result<Page> {
    let resource = find(&panel, &slug)?;
    let table = resource.table(Table::make());
    let key = resource.primary_key().to_owned();

    let mut builder = record::table(resource.model_table());

    let search = query.search.trim();
    if !search.is_empty() {
        let matches = table
            .columns
            .iter()
            .filter(|column| column.searchable)
            .map(|column| col(column.name.clone()).contains(search))
            .reduce(|left, right| left | right);
        if let Some(matches) = matches {
            builder = builder.filter(matches);
        }
    }

    for filter in &table.filters {
        let Some(value) = query
            .filters
            .get(&filter.name)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        let condition: Condition = match &filter.kind {
            FilterKind::Select { .. } => col(filter.column.clone()).eq(value.clone()),
            FilterKind::Ternary => col(filter.column.clone()).eq(value == "true" || value == "1"),
        };
        builder = builder.filter(condition);
    }

    let requested = query
        .sort
        .as_deref()
        .filter(|sort| {
            table
                .columns
                .iter()
                .any(|column| column.sortable && column.name == *sort)
        })
        .map(|sort| (sort.to_owned(), query.direction.as_deref() == Some("desc")));
    let (sort, descending) = requested
        .or_else(|| table.default_sort.clone())
        .unwrap_or_else(|| (key.clone(), true));
    builder = builder.order_by(if descending {
        col(sort.clone()).desc()
    } else {
        col(sort.clone()).asc()
    });

    let mut columns = vec![key.clone()];
    for column in &table.columns {
        for name in std::iter::once(column.name.as_str()).chain(column.extra_columns()) {
            if !columns.iter().any(|existing| existing == name) {
                columns.push(name.to_owned());
            }
        }
    }
    builder = builder.select(columns);

    let per_page = query
        .per_page
        .filter(|per_page| table.per_page_options.contains(per_page))
        .unwrap_or(table.per_page);

    let page = builder.paginate::<Record>(per_page).await?;
    let mut records = serde_json::to_value(&page)?;
    let booleans: Vec<&str> = table
        .columns
        .iter()
        .filter(|column| column.is_boolean())
        .map(|column| column.name.as_str())
        .collect();
    if let Some(rows) = records.get_mut("data").and_then(Value::as_array_mut) {
        for row in rows {
            if let Value::Object(map) = row {
                let mut record = Record(std::mem::take(map));
                record::coerce_booleans(&mut record, booleans.iter().copied());
                *map = record.0;
            }
        }
    }

    Ok(inertia::render(
        "Frs/ListRecords",
        props! {
            panel => panel.shell(Some(&slug)),
            resource => resource_props(&panel, resource.as_ref()),
            table => table.to_json(),
            records,
            query => json!({
                "search": query.search,
                "sort": sort,
                "direction": if descending { "desc" } else { "asc" },
                "perPage": per_page,
                "filters": query.filters,
            }),
        },
    ))
}

/// `GET /{panel}/{resource}/create`
pub async fn create(panel: Inject<Panel>, Params(slug): Params<String>) -> laravel::Result<Page> {
    let resource = find(&panel, &slug)?;
    if !resource.can_create() {
        return Err(laravel::abort(403));
    }
    let form = resource.form(Form::make());

    let mut defaults = Map::new();
    for field in form.visible(false) {
        defaults.insert(
            field.name.clone(),
            field.default.clone().unwrap_or(Value::Null),
        );
    }

    Ok(inertia::render(
        "Frs/CreateRecord",
        props! {
            panel => panel.shell(Some(&slug)),
            resource => resource_props(&panel, resource.as_ref()),
            form => form.to_json(false),
            record => defaults,
        },
    ))
}

/// `POST /{panel}/{resource}`
pub async fn store(
    panel: Inject<Panel>,
    Params(slug): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let resource = find(&panel, &slug)?;
    if !resource.can_create() {
        return Err(laravel::abort(403));
    }
    let form = resource.form(Form::make());
    let input: Map<String, Value> = request.parse()?;
    form.rules(resource.model_table(), None)
        .validate(&input)
        .await?;

    let mut values = record::values(form.visible(false), &input, false).await?;
    if resource.timestamps() {
        values = values
            .set("created_at", record::now())
            .set("updated_at", record::now());
    }
    record::table(resource.model_table()).insert(values).await?;

    notify(format!("{} created.", resource.model_label()))?;
    Ok(Redirect::to(panel.url(&[&slug])))
}

/// `GET /{panel}/{resource}/{record}/edit`
pub async fn edit(
    panel: Inject<Panel>,
    Params((slug, id)): Params<(String, String)>,
) -> laravel::Result<Page> {
    let resource = find(&panel, &slug)?;
    if !resource.can_edit() {
        return Err(laravel::abort(403));
    }
    let form = resource.form(Form::make());
    let key = resource.primary_key();

    let mut record: Record = record::table(resource.model_table())
        .filter(col(key).eq(record::key_from_str(&id)))
        .first::<Record>()
        .await?
        .or_abort(404)?;

    let toggles: Vec<&str> = form
        .visible(true)
        .filter(|field| field.kind() == FieldKind::Toggle)
        .map(|field| field.name())
        .collect();
    record::coerce_booleans(&mut record, toggles);

    let title = resource
        .record_title_attribute()
        .and_then(|attribute| record.0.get(attribute))
        .and_then(Value::as_str)
        .map(str::to_owned);

    let mut values = Map::new();
    values.insert(
        key.to_owned(),
        record.0.get(key).cloned().unwrap_or(Value::Null),
    );
    for field in form.visible(true) {
        let value = match field.kind() {
            FieldKind::Password => Value::Null,
            _ => record.0.get(field.name()).cloned().unwrap_or(Value::Null),
        };
        values.insert(field.name.clone(), value);
    }

    Ok(inertia::render(
        "Frs/EditRecord",
        props! {
            panel => panel.shell(Some(&slug)),
            resource => resource_props(&panel, resource.as_ref()),
            form => form.to_json(true),
            record => values,
            recordTitle => title,
            recordUrl => panel.url(&[&slug, &id]),
        },
    ))
}

/// `PUT /{panel}/{resource}/{record}`
pub async fn update(
    panel: Inject<Panel>,
    Params((slug, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    let resource = find(&panel, &slug)?;
    if !resource.can_edit() {
        return Err(laravel::abort(403));
    }
    let form = resource.form(Form::make());
    let key = resource.primary_key();
    let input: Map<String, Value> = request.parse()?;
    form.rules(resource.model_table(), Some(&Value::String(id.clone())))
        .validate(&input)
        .await?;

    let mut values = record::values(form.visible(true), &input, true).await?;
    if resource.timestamps() {
        values = values.set("updated_at", record::now());
    }
    let updated = record::table(resource.model_table())
        .filter(col(key).eq(record::key_from_str(&id)))
        .update(values)
        .await?;
    if updated == 0 {
        return Err(laravel::abort(404));
    }

    notify(format!("{} saved.", resource.model_label()))?;
    Ok(Redirect::to(panel.url(&[&slug])))
}

/// `DELETE /{panel}/{resource}/{record}`
pub async fn destroy(
    panel: Inject<Panel>,
    Params((slug, id)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let resource = find(&panel, &slug)?;
    if !resource.can_delete() {
        return Err(laravel::abort(403));
    }
    record::table(resource.model_table())
        .filter(col(resource.primary_key()).eq(record::key_from_str(&id)))
        .delete()
        .await?;

    notify(format!("{} deleted.", resource.model_label()))?;
    Ok(Redirect::to(panel.url(&[&slug])))
}

/// `POST /{panel}/{resource}/bulk-delete`
pub async fn bulk_destroy(
    panel: Inject<Panel>,
    Params(slug): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let resource = find(&panel, &slug)?;
    if !resource.can_delete() {
        return Err(laravel::abort(403));
    }
    let selection: BulkSelection = request.parse()?;
    let ids: Vec<DbValue<'static>> = selection.ids.iter().filter_map(record::key_value).collect();
    let deleted = if ids.is_empty() {
        0
    } else {
        record::table(resource.model_table())
            .filter(col(resource.primary_key()).is_in(ids))
            .delete()
            .await?
    };

    notify(format!(
        "Deleted {deleted} {}.",
        resource.plural_model_label().to_lowercase()
    ))?;
    Ok(Redirect::to(panel.url(&[&slug])))
}
