//! The panel's pages: a dashboard, then list, create, and edit pages for each resource.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::db::{Value as DbValue, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::actions::{self, ActionScope};
use crate::forms::{FieldKind, Form};
use crate::infolists::{self, Infolist};
use crate::panel::Panel;
use crate::query::{self, ListRequest};
use crate::record::{self, Record};
use crate::resource::Resource;
use crate::tables::Table;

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
        "canView": resource.can_view(),
        "canCreate": resource.can_create(),
        "canEdit": resource.can_edit(),
        "canDelete": resource.can_delete(),
    })
}

fn notify(message: impl Into<String>) -> laravel::Result<()> {
    inertia::flash("frs", json!({ "type": "success", "message": message.into() }))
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

    let request = ListRequest {
        search: &query.search,
        sort: query
            .sort
            .clone()
            .map(|sort| (sort, query.direction.as_deref() == Some("desc"))),
        filters: &query.filters,
    };
    let (builder, (sort, descending)) = query::build(resource.as_ref(), &table, &request);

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
                query::rename(&mut record);
                record::coerce_booleans(&mut record, booleans.iter().copied());
                let hidden = actions::hidden_for(&table.actions, &record.0);
                if !hidden.is_empty() {
                    record.0.insert("_hiddenActions".to_owned(), json!(hidden));
                }
                *map = record.0;
            }
        }
    }

    Ok(inertia::render(
        "Frs/ListRecords",
        props! {
            panel => panel.shell(Some(&slug)),
            resource => resource_props(&panel, resource.as_ref()),
            table => table.to_json().await?,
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
        defaults.insert(field.name.clone(), field.empty_value());
    }

    Ok(inertia::render(
        "Frs/CreateRecord",
        props! {
            panel => panel.shell(Some(&slug)),
            resource => resource_props(&panel, resource.as_ref()),
            form => form.to_json(false).await?,
            record => defaults,
        },
    ))
}

/// `POST /{panel}/{resource}`
pub async fn store(panel: Inject<Panel>, Params(slug): Params<String>, request: Request) -> laravel::Result<Redirect> {
    let resource = find(&panel, &slug)?;
    if !resource.can_create() {
        return Err(laravel::abort(403));
    }
    let form = resource.form(Form::make());
    let input: Map<String, Value> = request.parse()?;
    form.validate(&input, resource.model_table(), None).await?;

    let mut values = record::values(form.visible(false), &input, false).await?;
    if resource.timestamps() {
        values = values.set("created_at", record::now()).set("updated_at", record::now());
    }
    record::table(resource.model_table()).insert(values).await?;

    notify(format!("{} created.", resource.model_label()))?;
    Ok(Redirect::to(panel.url(&[&slug])))
}

/// The record with key `id`, or a 404.
async fn find_record(resource: &dyn Resource, id: &str) -> laravel::Result<Record> {
    record::table(resource.model_table())
        .filter(col(resource.primary_key()).eq(record::key_from_str(id)))
        .first::<Record>()
        .await?
        .or_abort(404)
}

/// The value of the resource's title attribute, such as "Keyboard" in "Edit Keyboard".
fn record_title(resource: &dyn Resource, record: &Record) -> Option<String> {
    let value = record.0.get(resource.record_title_attribute()?)?;
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

/// `GET /{panel}/{resource}/{record}`: the record's infolist.
pub async fn view(panel: Inject<Panel>, Params((slug, id)): Params<(String, String)>) -> laravel::Result<Page> {
    let resource = find(&panel, &slug)?;
    if !resource.can_view() {
        return Err(laravel::abort(403));
    }
    let mut infolist = resource.infolist(Infolist::make());
    if infolist.is_empty() {
        infolist = Infolist::from_form(&resource.form(Form::make()));
    }

    let mut record = find_record(resource.as_ref(), &id).await?;
    let entries = infolist.entries();
    let formats = |test: fn(&crate::infolists::EntryFormat) -> bool| -> Vec<&str> {
        entries
            .iter()
            .filter(|entry| entry.entry.as_ref().is_some_and(|spec| test(&spec.format)))
            .map(|entry| entry.name())
            .collect()
    };
    record::coerce_booleans(&mut record, formats(|format| format.is_boolean()));
    record::decode_json(&mut record, formats(|format| format.is_json()));

    // Entries such as `category.name` read the related record, nested under `category`.
    let relations = resource.relations();
    for name in infolists::relation_names(&entries) {
        let Some(relation) = relations.iter().find(|relation| relation.name == name) else {
            continue;
        };
        let related = match record.0.get(&relation.foreign_key).and_then(record::key_value) {
            Some(key) => db_first(&relation.table, &relation.owner_key, key).await?,
            None => None,
        };
        record
            .0
            .insert(name, related.map_or(Value::Null, |related| Value::Object(related.0)));
    }

    let title = record_title(resource.as_ref(), &record);
    let table = resource.table(Table::make());
    let hidden = actions::hidden_for(&table.actions, &record.0);
    Ok(inertia::render(
        "Frs/ViewRecord",
        props! {
            panel => panel.shell(Some(&slug)),
            resource => resource_props(&panel, resource.as_ref()),
            infolist => infolist.to_json().await?,
            actions => actions::to_json(&table.actions).await?,
            hiddenActions => hidden,
            record => record.0,
            recordTitle => title,
            recordUrl => panel.url(&[&slug, &id]),
        },
    ))
}

async fn db_first(table: &str, key: &str, value: DbValue<'static>) -> laravel::Result<Option<Record>> {
    record::table(table).filter(col(key).eq(value)).first::<Record>().await
}

/// `GET /{panel}/{resource}/{record}/edit`
pub async fn edit(panel: Inject<Panel>, Params((slug, id)): Params<(String, String)>) -> laravel::Result<Page> {
    let resource = find(&panel, &slug)?;
    if !resource.can_edit() {
        return Err(laravel::abort(403));
    }
    let form = resource.form(Form::make());
    let key = resource.primary_key();

    let mut record = find_record(resource.as_ref(), &id).await?;

    let toggles: Vec<&str> = form
        .visible(true)
        .filter(|field| field.kind().is_boolean())
        .map(|field| field.name())
        .collect();
    record::coerce_booleans(&mut record, toggles);
    let json_fields: Vec<&str> = form
        .visible(true)
        .filter(|field| field.kind().is_json())
        .map(|field| field.name())
        .collect();
    record::decode_json(&mut record, json_fields);

    let title = record_title(resource.as_ref(), &record);

    let mut values = Map::new();
    values.insert(key.to_owned(), record.0.get(key).cloned().unwrap_or(Value::Null));
    for field in form.visible(true) {
        let value = match field.kind() {
            FieldKind::Password => Value::Null,
            _ => record
                .0
                .get(field.name())
                .cloned()
                .filter(|value| !value.is_null())
                .unwrap_or_else(|| field.empty_value()),
        };
        values.insert(field.name.clone(), value);
    }

    Ok(inertia::render(
        "Frs/EditRecord",
        props! {
            panel => panel.shell(Some(&slug)),
            resource => resource_props(&panel, resource.as_ref()),
            form => form.to_json(true).await?,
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
    form.validate(&input, resource.model_table(), Some(&Value::String(id.clone())))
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
pub async fn destroy(panel: Inject<Panel>, Params((slug, id)): Params<(String, String)>) -> laravel::Result<Redirect> {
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

/// `POST /{panel}/{resource}/actions/{scope}/{action}`: run a custom action.
///
/// The body holds the action's form values, plus `_record` (the key a record action runs on) or
/// `_ids` (the keys a bulk action runs on).
pub async fn run_action(
    panel: Inject<Panel>,
    Params((slug, scope, name)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    let resource = find(&panel, &slug)?;
    let scope = match scope.as_str() {
        "record" => ActionScope::Record,
        "bulk" => ActionScope::Bulk,
        "header" => ActionScope::Header,
        _ => return Err(laravel::abort(404)),
    };
    let table = resource.table(Table::make());
    let action = table.action(scope, &name).or_abort(404)?;

    let mut data: Map<String, Value> = request.parse()?;
    let record_key = data.remove("_record");
    let selected = data.remove("_ids");

    let (record, ids) = match scope {
        ActionScope::Record => {
            let key = record_key.as_ref().and_then(|key| match key {
                Value::String(text) => Some(text.clone()),
                Value::Number(number) => Some(number.to_string()),
                _ => None,
            });
            let record = find_record(resource.as_ref(), &key.or_abort(404)?).await?;
            if !action.is_visible_for(&record.0) {
                return Err(laravel::abort(403));
            }
            let id = record.0.get(resource.primary_key()).cloned().unwrap_or(Value::Null);
            (Some(record.0), vec![id])
        }
        ActionScope::Bulk => match selected {
            Some(Value::Array(ids)) if !ids.is_empty() => (None, ids),
            _ => return Err(laravel::abort(422)),
        },
        ActionScope::Header => (None, Vec::new()),
    };

    let form = action.form_schema();
    form.validate(&data, resource.model_table(), None).await?;
    let names: Vec<&str> = form.visible(false).map(|field| field.name()).collect();
    data.retain(|key, _| names.contains(&key.as_str()));

    action
        .run(resource.model_table(), resource.primary_key(), record, ids, data)
        .await?;

    notify(action.success_message())?;
    Ok(Redirect::back())
}
