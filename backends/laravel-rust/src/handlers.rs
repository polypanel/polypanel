//! The panel's pages: a dashboard, then list, create, and edit pages for each resource.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::db::{Value as DbValue, Values, col};
use laravel::http::{Download, IntoResponse, Response};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::actions::{self, ActionScope};
use crate::auth::Viewer;
use crate::forms::{FieldKind, Form};
use crate::infolists::{self, Infolist};
use crate::pages::CustomPage;
use crate::panel::{CurrentPanel, Panel};
use crate::params::Params;
use crate::query::{self, ListRequest};
use crate::record::{self, Record};
use crate::relation_managers;
use crate::resource::Resource;
use crate::tables::{Column, RecordUrl, Table, TextColumn};
use crate::{pivots, uploads, wizard};

#[laravel::query]
#[derive(serde::Serialize)]
pub struct ListQuery {
    #[default]
    pub(crate) search: String,
    pub(crate) sort: Option<String>,
    pub(crate) direction: Option<String>,
    pub(crate) per_page: Option<u64>,
    #[default]
    pub(crate) filters: HashMap<String, String>,
    /// What each column's own search box holds, by column name.
    #[default]
    pub(crate) column_search: HashMap<String, String>,
    /// The column to group rows by, or `none` for no grouping when the table has a default.
    pub(crate) group: Option<String>,
    pub(crate) group_direction: Option<String>,
    /// Comma-separated keys of the selected rows, for an export of only those.
    #[serde(skip_serializing)]
    pub(crate) ids: Option<String>,
    /// Requested page number for paginated endpoints.
    #[serde(skip_serializing)]
    pub(crate) page: Option<u64>,
}

impl ListQuery {
    /// The group the rows are in: the one asked for if the table has it, else the table's
    /// default, unless `none` was asked for.
    pub(crate) fn group(&self, table: &Table) -> Option<(String, bool)> {
        let name = match self.group.as_deref() {
            Some("none") => return None,
            Some(name) if table.group(name).is_some() => name.to_owned(),
            _ => table.default_group.clone().filter(|name| table.group(name).is_some())?,
        };
        Some((name, self.group_direction.as_deref() == Some("desc")))
    }
}

#[laravel::input]
pub struct BulkSelection {
    ids: Vec<Value>,
}

/// Run `work` in a database transaction when the panel or the resource asks for one, so a failing
/// lifecycle hook leaves nothing behind.
pub(crate) async fn atomic<T>(
    panel: &Panel,
    resource: &dyn Resource,
    work: impl Future<Output = laravel::Result<T>> + Send,
) -> laravel::Result<T> {
    if resource
        .database_transactions()
        .unwrap_or_else(|| panel.has_database_transactions())
    {
        laravel::db::transaction(async move |_tx| work.await).await
    } else {
        work.await
    }
}

/// The resource with the slug `slug`, when the request's URL is where it's served: under its
/// cluster, or its parent record.
pub(crate) fn find(panel: &Panel, slug: &str) -> laravel::Result<Arc<dyn Resource>> {
    panel
        .resource(slug)
        .filter(|resource| crate::structure::serves(resource.as_ref()))
        .cloned()
        .or_abort(404)
}

/// Resolve a published dynamic module when `panel.has_dynamic_modules()` is enabled and no
/// traditional resource, cluster, or nested scope claims `slug`.
async fn find_dynamic(panel: &Panel, slug: &str) -> laravel::Result<Option<crate::engine::SchemaRecord>> {
    if !panel.has_dynamic_modules()
        || panel.resource(slug).is_some()
        || crate::structure::cluster().is_some()
        || crate::structure::nesting().is_some()
    {
        return Ok(None);
    }
    crate::dynamic::DynamicModuleResolver::find_by_slug(&panel.schema_engine(), panel, slug).await
}

/// The resource's labels and URL, with what `viewer` may do: to `record` on a record's own
/// pages, and in general on the list and create pages (where rows carry their own `_can`).
pub(crate) fn resource_props(
    panel: &Panel,
    resource: &dyn Resource,
    viewer: &Viewer,
    record: Option<&Map<String, Value>>,
) -> Value {
    let slug = resource.slug();
    let can = permissions(resource, viewer, record);
    json!({
        "slug": slug,
        "label": resource.model_label(),
        "pluralLabel": resource.plural_model_label(),
        "primaryKey": resource.primary_key(),
        "url": panel.url(&[&slug]),
        "canView": can["view"],
        "canCreate": resource.can_create(viewer),
        "canReorder": resource.can_reorder(viewer),
        "canEdit": can["edit"],
        "canDelete": can["delete"],
        "canRestore": can["restore"],
        "canForceDelete": can["forceDelete"],
        "trashed": can["trashed"],
        "softDeletes": resource.soft_deletes(),
        "simple": resource.simple(),
        "breadcrumbs": crate::structure::breadcrumbs(panel, resource),
    })
}

/// What `viewer` may do to `record`; without a record, everything, for the list page.
pub(crate) fn permissions(resource: &dyn Resource, viewer: &Viewer, record: Option<&Map<String, Value>>) -> Value {
    match record {
        Some(record) => {
            let trashed = resource.soft_deletes() && record.get("deleted_at").is_some_and(|value| !value.is_null());
            json!({
                "trashed": trashed,
                "view": resource.can_view(viewer, record),
                "edit": !trashed && resource.can_edit(viewer, record),
                "delete": Removal::Delete.allowed(resource, viewer, record),
                "restore": Removal::Restore.allowed(resource, viewer, record),
                "forceDelete": Removal::ForceDelete.allowed(resource, viewer, record),
            })
        }
        None => {
            json!({ "trashed": false, "view": true, "edit": true, "delete": true, "restore": false, "forceDelete": false })
        }
    }
}

pub(crate) fn deny(allowed: bool) -> laravel::Result<()> {
    if allowed { Ok(()) } else { Err(laravel::abort(403)) }
}

/// `POST /{panel}/locale` with `locale`: show the panel in that language from now on.
pub async fn switch_locale(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    let input: Map<String, Value> = request.parse()?;
    if let Some(locale) = input.get("locale").and_then(Value::as_str)
        && panel.supports(locale)
        && let Ok(session) = request.session()
    {
        session.put(crate::panel::LOCALE, locale);
    }
    Ok(Redirect::back())
}

/// `message` in the viewer's language, with `:label` filled by a translated label.
pub(crate) fn say(panel: &Panel, viewer: &Viewer, message: &str, label: &str, count: Option<u64>) -> String {
    let locale = viewer.locale();
    let label = panel.translate(locale, label, &[]);
    let count = count.map(|count| count.to_string()).unwrap_or_default();
    panel.translate(locale, message, &[("label", &label), ("count", &count)])
}

pub(crate) fn notify(message: impl Into<String>) -> laravel::Result<()> {
    inertia::flash("polypanel", json!({ "type": "success", "message": message.into() }))
}

#[laravel::query]
pub struct DashboardQuery {
    /// The dashboard filters' values, by field name.
    #[default]
    filters: HashMap<String, String>,
}

/// `GET /{panel}`: the dashboard with the panel's widgets, narrowed by its filters.
pub async fn dashboard(panel: CurrentPanel, request: Request) -> laravel::Result<Page> {
    let viewer = panel.viewer(&request).await?;
    let query: DashboardQuery = request.query().await?;
    let values = panel.dashboard_filter_values(&query.filters);
    let mut widgets = Vec::with_capacity(panel.widgets().len());
    for (id, widget) in panel.widgets().iter().enumerate() {
        widgets.extend(widget.resolve(id, &panel, &viewer, &values).await?);
    }
    let filters = match panel.dashboard_filter_form() {
        Some(form) => json!({ "form": form.to_json(false).await?, "values": values }),
        None => Value::Null,
    };

    Ok(inertia::render(
        "PolyPanel/Dashboard",
        props! {
            panel => panel.shell(None, &viewer).await?,
            widgets,
            filters,
        },
    ))
}

/// `GET /{panel}/widgets/{widget}`: one dashboard widget's JSON, with the dashboard's filters,
/// for a widget that polls.
pub async fn widget(panel: CurrentPanel, Params(id): Params<usize>, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let query: DashboardQuery = request.query().await?;
    let values = panel.dashboard_filter_values(&query.filters);
    let widget = panel.widgets().get(id).or_abort(404)?;
    let value = widget.resolve(id, &panel, &viewer, &values).await?.or_abort(404)?;
    Ok(Json(value))
}

/// `GET /{panel}/{page}` for a custom page: its component with the panel shell, its title, and
/// its own props.
async fn custom_page(panel: &Panel, page: &dyn CustomPage, request: &Request) -> laravel::Result<Page> {
    let viewer = panel.viewer(request).await?;
    deny(page.can_access(&viewer))?;
    let mut props = page.props(&viewer).await?;
    props.insert("panel".to_owned(), panel.shell(Some(page.slug()), &viewer).await?);
    props.insert("title".to_owned(), json!(page.title()));
    Ok(inertia::render(page.component(), props))
}

/// `GET /{panel}/{resource}`: a searchable, sortable, filterable, paginated table.
pub async fn index(
    panel: CurrentPanel,
    Params(slug): Params<String>,
    Query(query): Query<ListQuery>,
    request: Request,
) -> laravel::Result<Page> {
    if panel.resource(&slug).is_none()
        && let Some(page) = panel.page(&slug)
        && page.cluster().map(str::to_owned) == crate::structure::cluster()
        && crate::structure::nesting().is_none()
    {
        return custom_page(&panel, page.as_ref(), &request).await;
    }
    if let Some(schema) = find_dynamic(&panel, &slug).await? {
        return crate::dynamic::render_index(&panel, &schema, &query, &request).await;
    }
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    deny(resource.can_view_any(&viewer))?;
    let table = resource.table(Table::make());

    let list = ListRequest {
        search: &query.search,
        sort: query
            .sort
            .clone()
            .map(|sort| (sort, query.direction.as_deref() == Some("desc"))),
        filters: &query.filters,
        column_search: &query.column_search,
        group: query.group(&table),
    };
    let (builder, (sort, descending)) = query::build(resource.as_ref(), &table, &list);

    let per_page = query
        .per_page
        .filter(|per_page| table.per_page_options.contains(per_page))
        .unwrap_or(table.per_page);

    // A table that defers loading leaves its rows out of the first render, and loads them when
    // the page asks for them in a partial reload.
    let load = !table.defer_loading
        || request
            .header("x-inertia-partial-data")
            .is_some_and(|only| only.split(',').any(|prop| prop.trim() == "records"));
    let (records, summaries) = if load {
        let page = builder.paginate::<Record>(per_page).await?;
        let summaries = query::summaries(resource.as_ref(), &table, &list).await?;
        let group = list.group.as_ref().and_then(|(name, _)| table.group(name));
        let mut records = serde_json::to_value(&page)?;
        let booleans: Vec<&str> = table
            .columns
            .iter()
            .filter(|column| column.is_boolean())
            .map(|column| column.name.as_str())
            .collect();
        let images = image_columns(&table);
        if let Some(rows) = records.get_mut("data").and_then(Value::as_array_mut) {
            for row in rows {
                if let Value::Object(map) = row {
                    let mut record = Record(std::mem::take(map));
                    query::rename(&mut record);
                    record::coerce_booleans(&mut record, booleans.iter().copied());
                    uploads::attach_urls(&images, &mut record.0).await;
                    let hidden = actions::hidden_for(&table.actions, &record.0);
                    if !hidden.is_empty() {
                        record.0.insert("_hiddenActions".to_owned(), json!(hidden));
                    }
                    let can = permissions(resource.as_ref(), &viewer, Some(&record.0));
                    record.0.insert("_can".to_owned(), can);
                    if let Some(group) = group {
                        let value = group
                            .column
                            .split('.')
                            .try_fold(&Value::Object(record.0.clone()), |value, key| value.get(key))
                            .cloned()
                            .unwrap_or(Value::Null);
                        let (key, title) = group.title(&value);
                        let title = if key.is_empty() {
                            panel.translate(viewer.locale(), "None", &[])
                        } else {
                            panel.translate(viewer.locale(), &title, &[])
                        };
                        record
                            .0
                            .insert("_group".to_owned(), json!({ "key": key, "title": title }));
                    }
                    if let RecordUrl::Custom(url) = &table.record_url
                        && let Some(url) = url(&record.0)
                    {
                        record.0.insert("_url".to_owned(), json!(url));
                    }
                    *map = record.0;
                }
            }
        }
        (records, json!(summaries))
    } else {
        (Value::Null, Value::Null)
    };

    let mut schema = table.to_json().await?;
    if resource.soft_deletes()
        && let Some(filters) = schema["filters"].as_array_mut()
    {
        filters.push(json!({
            "name": query::TRASHED,
            "column": "deleted_at",
            "label": panel.translate(viewer.locale(), "Trashed records", &[]),
            "type": "select",
            "placeholder": panel.translate(viewer.locale(), "Without trashed records", &[]),
            "options": [
                { "value": "with", "label": panel.translate(viewer.locale(), "With trashed records", &[]) },
                { "value": "only", "label": panel.translate(viewer.locale(), "Only trashed records", &[]) },
            ],
        }));
    }
    let locale = viewer.locale().to_owned();
    let indicators = query::indicators(
        &table,
        schema["filters"].as_array().map(Vec::as_slice).unwrap_or_default(),
        &query.filters,
        resource.model_table(),
        &|text, params| panel.translate(&locale, text, params),
    );

    // A simple resource creates records in a modal on this page.
    let create_form = if resource.simple() && resource.can_create(&viewer) {
        let form = resource.form(Form::make());
        json!({ "form": form.to_json(false).await?, "record": create_defaults(&form) })
    } else {
        Value::Null
    };

    Ok(inertia::render(
        "PolyPanel/ListRecords",
        props! {
            panel => panel.shell(Some(&slug), &viewer).await?,
            resource => resource_props(&panel, resource.as_ref(), &viewer, None),
            subNavigation => crate::structure::sub_navigation(&panel, resource.as_ref(), &viewer, None, ""),
            table => schema,
            indicators,
            records => deferrable(table.defer_loading, records),
            summaries => deferrable(table.defer_loading, summaries),
            createForm => create_form,
            query => json!({
                "search": query.search,
                "sort": sort,
                "direction": if descending { "desc" } else { "asc" },
                "perPage": per_page,
                "filters": query.filters,
                "columnSearch": query.column_search,
                "group": list.group.as_ref().map(|(name, _)| name),
                "groupDirection": if list.group.as_ref().is_some_and(|(_, descending)| *descending) { "desc" } else { "asc" },
            }),
        },
    ))
}

/// `value` as a prop, deferred when `defer` says so.
fn deferrable(defer: bool, value: Value) -> inertia::Prop {
    if defer {
        inertia::defer(async move || value)
    } else {
        inertia::Prop::value(value)
    }
}

/// What a create form starts with: each visible field's empty value.
fn create_defaults(form: &Form) -> Map<String, Value> {
    form.visible(false)
        .map(|field| (field.name.clone(), field.empty_value()))
        .collect()
}

/// `GET /{panel}/{resource}/create`: the create page, or for a simple resource, the list page
/// with the create modal open.
pub async fn create(panel: CurrentPanel, Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    if let Some(schema) = find_dynamic(&panel, &slug).await? {
        return crate::dynamic::render_create(&panel, &schema, &request).await;
    }
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    deny(resource.can_create(&viewer))?;
    if resource.simple() {
        let list = Redirect::to(panel.url(&[&slug])).with_query([("create", "1")]);
        return Ok(list.into_response());
    }
    let form = resource.form(Form::make());

    Ok(inertia::render(
        "PolyPanel/CreateRecord",
        props! {
            panel => panel.shell(Some(&slug), &viewer).await?,
            resource => resource_props(&panel, resource.as_ref(), &viewer, None),
            subNavigation => crate::structure::sub_navigation(&panel, resource.as_ref(), &viewer, None, ""),
            form => form.to_json(false).await?,
            record => create_defaults(&form),
        },
    )
    .into_response())
}

/// Where a saved form goes: back where it was opened when that was a modal (the list page, with
/// its search and filters), else the list page.
fn after_saving(panel: &Panel, slug: &str, request: &Request) -> Response {
    if request.header(MODAL_HEADER).is_some() {
        Redirect::back().into_response()
    } else {
        Redirect::to(panel.url(&[slug])).into_response()
    }
}

/// Sent by forms in a modal, such as a simple resource's create and edit forms.
const MODAL_HEADER: &str = "x-polypanel-modal";

/// `POST /{panel}/{resource}`
pub async fn store(panel: CurrentPanel, Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    if let Some(schema) = find_dynamic(&panel, &slug).await? {
        return crate::dynamic::handle_store(&panel, &schema, &request).await;
    }
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    deny(resource.can_create(&viewer))?;
    let form = resource.form(Form::make());
    let mut input: Map<String, Value> = request.parse()?;
    form.clean(&mut input);
    if let Some(checked) = wizard::check_step(&form, &mut input, resource.model_table(), None).await? {
        return Ok(checked);
    }
    form.validate(&input, resource.model_table(), None).await?;
    form.clear_hidden(false, &mut input);
    uploads::check(&form, false, &input, None, &request)?;

    atomic(&panel, resource.as_ref(), async {
        let submitted: Vec<String> = input.keys().cloned().collect();
        resource.mutate_before_create(&mut input, &viewer);
        let mut values = record::values(form.visible(false), &input, false).await?;
        values = record::extra_values(values, &input, &form, &submitted);
        if resource.timestamps() {
            values = values.set("created_at", record::now()).set("updated_at", record::now());
        }
        if let Some(column) = resource.table(Table::make()).reorder_column
            && !input.contains_key(&column)
        {
            // New records go to the end of a reorderable table.
            let last = record::table(resource.model_table())
                .select([col(column.clone()).max().alias("last")])
                .first::<Record>()
                .await?
                .and_then(|row| row.0.get("last").and_then(Value::as_i64))
                .unwrap_or(0);
            values = values.set(column.as_str(), last + 1);
        }
        let id = record::table(resource.model_table())
            .insert_get_id(
                crate::tenancy::owned(values, resource.model_table()),
                resource.primary_key(),
            )
            .await?;
        pivots::sync(
            &form,
            false,
            resource.model_table(),
            DbValue::BigInteger(Some(id)),
            &input,
        )
        .await?;

        if let Some(mut created) = record::table(resource.model_table())
            .filter(col(resource.primary_key()).eq(id))
            .first::<Record>()
            .await?
        {
            normalize(resource.as_ref(), &mut created);
            resource.after_create(&created.0, &viewer).await?;
        }
        Ok(())
    })
    .await?;

    notify(say(&panel, &viewer, ":label created.", &resource.model_label(), None))?;
    Ok(after_saving(&panel, &slug, &request))
}

/// `POST /{panel}/{resource}/form-state`: run a live field's `after_state_updated` hook on the
/// form's values, and answer with the fields it changed.
pub async fn form_state(
    panel: CurrentPanel,
    Params(slug): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let body: Map<String, Value> = request.parse()?;
    let editing = match body.get("record") {
        Some(Value::Null) | None => {
            deny(resource.can_create(&viewer))?;
            false
        }
        Some(key) => {
            let id = match key {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let current = find_record(resource.as_ref(), &id).await?;
            deny(permissions(resource.as_ref(), &viewer, Some(&current.0))["edit"] == true)?;
            true
        }
    };
    let data = match body.get("data") {
        Some(Value::Object(data)) => data.clone(),
        _ => return Err(laravel::abort(422)),
    };
    let form = resource.form(Form::make());
    Ok(Json(live_changes(&form, editing, &body, &data)))
}

/// The answer to a live field's request: the top-level values its hook changed. `field` is the
/// field's path in the form's values, such as `variants.0.sku` inside a repeater.
pub(crate) fn live_changes(form: &Form, editing: bool, body: &Map<String, Value>, data: &Map<String, Value>) -> Value {
    let path = body.get("field").and_then(Value::as_str).unwrap_or_default();
    let old = body.get("old").cloned().unwrap_or(Value::Null);
    json!({ "changes": crate::forms::update_live(form, editing, data, path, old) })
}

/// The record with key `id`, or a 404, normalized with [`normalize`].
pub(crate) async fn find_record(resource: &dyn Resource, id: &str) -> laravel::Result<Record> {
    let mut found = record::table(resource.model_table())
        .filter(col(resource.primary_key()).eq(record::key_from_str(id)))
        .first::<Record>()
        .await?
        .or_abort(404)?;
    normalize(resource, &mut found);
    Ok(found)
}

/// Turn the 0 and 1 of boolean form fields and table columns into `false` and `true`, and the
/// JSON text of list and object fields into JSON, so policies and hooks see real values.
pub(crate) fn normalize(resource: &dyn Resource, found: &mut Record) {
    let form = resource.form(Form::make());
    let table = resource.table(Table::make());
    let booleans: Vec<&str> = form
        .fields()
        .into_iter()
        .filter(|field| field.kind().is_boolean())
        .map(|field| field.name())
        .chain(
            table
                .columns
                .iter()
                .filter(|column| column.is_boolean())
                .map(|column| column.name.as_str()),
        )
        .collect();
    record::coerce_booleans(found, booleans);
    let json_fields: Vec<&str> = form
        .fields()
        .into_iter()
        .filter(|field| field.is_json())
        .map(|field| field.name())
        .collect();
    record::decode_json(found, json_fields);
}

/// The value of the resource's title attribute, such as "Keyboard" in "Edit Keyboard".
pub(crate) fn record_title(resource: &dyn Resource, record: &Record) -> Option<String> {
    let value = record.0.get(resource.record_title_attribute()?)?;
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

/// `GET /{panel}/{resource}/{record}`: the record's infolist.
pub async fn view(
    panel: CurrentPanel,
    Params((slug, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Page> {
    if let Some(schema) = find_dynamic(&panel, &slug).await? {
        return crate::dynamic::render_view(&panel, &schema, &id, &request).await;
    }
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let mut infolist = resource.infolist(Infolist::make());
    if infolist.is_empty() {
        infolist = Infolist::from_form(&resource.form(Form::make()));
    }

    let mut record = find_record(resource.as_ref(), &id).await?;
    deny(resource.can_view(&viewer, &record.0))?;
    // Many-to-many choices, for entries named like their fields.
    let form = resource.form(Form::make());
    pivots::load(&form, resource.model_table(), record::key_from_str(&id), &mut record.0).await?;
    let props = resource_props(&panel, resource.as_ref(), &viewer, Some(&record.0));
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
    let files: Vec<(String, String)> = entries
        .iter()
        .filter_map(|entry| Some((entry.name.clone(), entry.entry.as_ref()?.format.disk()?.to_owned())))
        .collect();
    uploads::attach_urls(&files, &mut record.0).await;
    let managers = relation_managers::props(&panel, resource.as_ref(), &viewer, &record, &id, false).await?;
    let sub_navigation =
        crate::structure::sub_navigation(&panel, resource.as_ref(), &viewer, Some((&record.0, &id)), "view");
    Ok(inertia::render(
        "PolyPanel/ViewRecord",
        props! {
            panel => panel.shell(Some(&slug), &viewer).await?,
            resource => props,
            subNavigation => sub_navigation,
            relationGroups => crate::structure::relation_groups(resource.as_ref()),
            infolist => infolist.to_json().await?,
            actions => actions::to_json(&table.actions).await?,
            hiddenActions => hidden,
            record => record.0,
            recordTitle => title,
            recordUrl => panel.url(&[&slug, &id]),
            relationManagers => managers,
        },
    ))
}

async fn db_first(table: &str, key: &str, value: DbValue<'static>) -> laravel::Result<Option<Record>> {
    record::table(table).filter(col(key).eq(value)).first::<Record>().await
}

/// `GET /{panel}/{resource}/{record}/edit`: the edit page, or for a simple resource, the list
/// page with the edit modal open.
pub async fn edit(
    panel: CurrentPanel,
    Params((slug, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    if let Some(schema) = find_dynamic(&panel, &slug).await? {
        return crate::dynamic::render_edit(&panel, &schema, &id, &request).await;
    }
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let form = resource.form(Form::make());

    let mut record = find_record(resource.as_ref(), &id).await?;
    deny(permissions(resource.as_ref(), &viewer, Some(&record.0))["edit"] == true)?;
    if resource.simple() {
        let list = Redirect::to(panel.url(&[&slug])).with_query([("edit", id.as_str())]);
        return Ok(list.into_response());
    }
    let props = resource_props(&panel, resource.as_ref(), &viewer, Some(&record.0));

    let title = record_title(resource.as_ref(), &record);
    let managers = relation_managers::props(&panel, resource.as_ref(), &viewer, &record, &id, true).await?;
    let sub_navigation =
        crate::structure::sub_navigation(&panel, resource.as_ref(), &viewer, Some((&record.0, &id)), "edit");
    let values = edit_values(resource.as_ref(), &form, &mut record, &id).await?;

    Ok(inertia::render(
        "PolyPanel/EditRecord",
        props! {
            panel => panel.shell(Some(&slug), &viewer).await?,
            resource => props,
            subNavigation => sub_navigation,
            relationGroups => crate::structure::relation_groups(resource.as_ref()),
            form => form.to_json(true).await?,
            record => values,
            recordTitle => title,
            recordUrl => panel.url(&[&slug, &id]),
            relationManagers => managers,
        },
    )
    .into_response())
}

/// What the edit form of `record` starts with, its many-to-many choices and files' URLs included.
async fn edit_values(
    resource: &dyn Resource,
    form: &Form,
    record: &mut Record,
    id: &str,
) -> laravel::Result<Map<String, Value>> {
    pivots::load(form, resource.model_table(), record::key_from_str(id), &mut record.0).await?;
    let mut values = form_values(form, record, resource.primary_key());
    uploads::attach_form_urls(form, &mut values).await;
    Ok(values)
}

/// `GET /{panel}/{resource}/{record}/form`: the edit form and its values, for a modal.
pub async fn edit_form(
    panel: CurrentPanel,
    Params((slug, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let form = resource.form(Form::make());
    let mut record = find_record(resource.as_ref(), &id).await?;
    deny(permissions(resource.as_ref(), &viewer, Some(&record.0))["edit"] == true)?;
    let title = record_title(resource.as_ref(), &record);
    let values = edit_values(resource.as_ref(), &form, &mut record, &id).await?;
    Ok(Json(json!({
        "form": form.to_json(true).await?,
        "record": values,
        "recordTitle": title,
        "recordUrl": panel.url(&[&slug, &id]),
    })))
}

/// The table's image columns as (name, disk) pairs, for their files' URLs.
pub(crate) fn image_columns(table: &Table) -> Vec<(String, String)> {
    table
        .columns
        .iter()
        .filter_map(|column| Some((column.name.clone(), column.image_disk()?.to_owned())))
        .collect()
}

/// What the edit form starts with: the record's key and each visible field's value, with booleans
/// and JSON decoded, and a blank password.
pub(crate) fn form_values(form: &Form, record: &mut Record, key: &str) -> Map<String, Value> {
    let toggles: Vec<&str> = form
        .visible(true)
        .filter(|field| field.kind().is_boolean())
        .map(|field| field.name())
        .collect();
    record::coerce_booleans(record, toggles);
    let json_fields: Vec<&str> = form
        .visible(true)
        .filter(|field| field.is_json())
        .map(|field| field.name())
        .collect();
    record::decode_json(record, json_fields);

    let mut values = Map::new();
    values.insert(key.to_owned(), record.0.get(key).cloned().unwrap_or(Value::Null));
    for field in form.visible(true) {
        let value = match field.kind() {
            FieldKind::Password => Value::Null,
            FieldKind::MorphToSelect => {
                let column = |suffix: &str| {
                    record
                        .0
                        .get(&format!("{}_{suffix}", field.name()))
                        .cloned()
                        .filter(|value| !value.is_null())
                };
                match (column("type"), column("id")) {
                    (Some(kind), Some(id)) => json!({ "type": kind, "id": id }),
                    _ => Value::Null,
                }
            }
            _ => record
                .0
                .get(field.name())
                .cloned()
                .filter(|value| !value.is_null())
                .unwrap_or_else(|| field.empty_value()),
        };
        values.insert(field.name.clone(), value);
    }
    values
}

/// `PUT /{panel}/{resource}/{record}`
pub async fn update(
    panel: CurrentPanel,
    Params((slug, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    if let Some(schema) = find_dynamic(&panel, &slug).await? {
        return crate::dynamic::handle_update(&panel, &schema, &id, &request).await;
    }
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let current = find_record(resource.as_ref(), &id).await?;
    deny(permissions(resource.as_ref(), &viewer, Some(&current.0))["edit"] == true)?;
    let form = resource.form(Form::make());
    let key = resource.primary_key();
    let mut input: Map<String, Value> = request.parse()?;
    form.clean(&mut input);
    if let Some(checked) = wizard::check_step(
        &form,
        &mut input,
        resource.model_table(),
        Some(&Value::String(id.clone())),
    )
    .await?
    {
        return Ok(checked);
    }
    form.validate(&input, resource.model_table(), Some(&Value::String(id.clone())))
        .await?;
    form.clear_hidden(true, &mut input);
    uploads::check(&form, true, &input, Some(&current.0), &request)?;

    let saved = atomic(&panel, resource.as_ref(), async {
        let submitted: Vec<String> = input.keys().cloned().collect();
        resource.mutate_before_save(&mut input, &current.0, &viewer);
        let mut values = record::values(form.visible(true), &input, true).await?;
        values = record::extra_values(values, &input, &form, &submitted);
        if resource.timestamps() {
            values = values.set("updated_at", record::now());
        }
        record::table(resource.model_table())
            .filter(col(key).eq(record::key_from_str(&id)))
            .update(values)
            .await?;
        pivots::sync(&form, true, resource.model_table(), record::key_from_str(&id), &input).await?;

        let saved = find_record(resource.as_ref(), &id).await?;
        resource.after_save(&saved.0, &viewer).await?;
        Ok(saved)
    })
    .await?;
    // Only once the save is kept: files the record no longer uses.
    uploads::clean_up(&form, &current.0, &saved.0).await;

    notify(say(&panel, &viewer, ":label saved.", &resource.model_label(), None))?;
    Ok(after_saving(&panel, &slug, &request))
}

/// What a delete-like route does to records.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Removal {
    /// Trash the record with soft deletes, else delete it.
    Delete,
    /// Clear a trashed record's `deleted_at`.
    Restore,
    /// Delete a trashed record for good.
    ForceDelete,
}

impl Removal {
    fn to_dynamic(self) -> crate::dynamic::DynamicRemoval {
        match self {
            Self::Delete => crate::dynamic::DynamicRemoval::Delete,
            Self::Restore => crate::dynamic::DynamicRemoval::Restore,
            Self::ForceDelete => crate::dynamic::DynamicRemoval::ForceDelete,
        }
    }

    /// Whether the operation applies to `record` and `viewer` may do it.
    fn allowed(self, resource: &dyn Resource, viewer: &Viewer, record: &Map<String, Value>) -> bool {
        let trashed = resource.soft_deletes() && record.get("deleted_at").is_some_and(|value| !value.is_null());
        match self {
            Self::Delete => !trashed && resource.can_delete(viewer, record),
            Self::Restore => trashed && resource.can_restore(viewer, record),
            Self::ForceDelete => trashed && resource.can_force_delete(viewer, record),
        }
    }

    fn single_message(self) -> &'static str {
        match self {
            Self::Delete => ":label deleted.",
            Self::Restore => ":label restored.",
            Self::ForceDelete => ":label deleted for good.",
        }
    }

    fn bulk_message(self) -> &'static str {
        match self {
            Self::Delete => "Deleted :count :label.",
            Self::Restore => "Restored :count :label.",
            Self::ForceDelete => "Deleted :count :label for good.",
        }
    }

    /// Apply the operation to `records`, with the lifecycle hooks around it.
    async fn apply(self, resource: &dyn Resource, viewer: &Viewer, records: &[Record]) -> laravel::Result<u64> {
        let key = resource.primary_key();
        if self != Self::Restore {
            for record in records {
                resource.before_delete(&record.0, viewer).await?;
            }
        }
        let keys: Vec<DbValue<'static>> = records
            .iter()
            .filter_map(|record| record.0.get(key).and_then(record::key_value))
            .collect();
        if keys.is_empty() {
            return Ok(0);
        }
        if matches!(self, Self::ForceDelete) || (self == Self::Delete && !resource.soft_deletes()) {
            pivots::detach_all(&resource.form(Form::make()), resource.model_table(), &keys).await?;
        }
        let query = record::table(resource.model_table()).filter(col(key).is_in(keys));
        let count = match self {
            Self::Delete if resource.soft_deletes() => {
                query
                    .update(laravel::db::Values::new().set("deleted_at", record::now()))
                    .await?
            }
            Self::Restore => {
                query
                    .update(laravel::db::Values::new().set("deleted_at", DbValue::Timestamp(None)))
                    .await?
            }
            Self::Delete | Self::ForceDelete => query.delete().await?,
        };
        for record in records {
            match self {
                Self::Restore => resource.after_restore(&record.0, viewer).await?,
                _ => resource.after_delete(&record.0, viewer).await?,
            }
        }
        Ok(count)
    }
}

/// One record: delete, restore, or force delete it.
async fn remove_one(
    panel: &Panel,
    slug: &str,
    id: &str,
    request: &Request,
    removal: Removal,
) -> laravel::Result<Redirect> {
    if let Some(schema) = find_dynamic(panel, slug).await? {
        return crate::dynamic::handle_remove_one(panel, &schema, id, request, removal.to_dynamic()).await;
    }
    let resource = find(panel, slug)?;
    if removal != Removal::Delete && !resource.soft_deletes() {
        return Err(laravel::abort(404));
    }
    let viewer = panel.viewer(request).await?;
    let record = find_record(resource.as_ref(), id).await?;
    deny(removal.allowed(resource.as_ref(), &viewer, &record.0))?;

    atomic(
        panel,
        resource.as_ref(),
        removal.apply(resource.as_ref(), &viewer, std::slice::from_ref(&record)),
    )
    .await?;

    notify(say(
        panel,
        &viewer,
        removal.single_message(),
        &resource.model_label(),
        None,
    ))?;
    Ok(match removal {
        Removal::Restore => Redirect::back(),
        _ => Redirect::to(panel.url(&[slug])),
    })
}

/// The selected records: delete, restore, or force delete those the viewer may.
async fn remove_many(panel: &Panel, slug: &str, request: &Request, removal: Removal) -> laravel::Result<Redirect> {
    if let Some(schema) = find_dynamic(panel, slug).await? {
        let selection: BulkSelection = request.parse()?;
        return crate::dynamic::handle_remove_many(panel, &schema, &selection.ids, request, removal.to_dynamic()).await;
    }
    let resource = find(panel, slug)?;
    if removal != Removal::Delete && !resource.soft_deletes() {
        return Err(laravel::abort(404));
    }
    let viewer = panel.viewer(request).await?;
    let selection: BulkSelection = request.parse()?;
    let ids: Vec<DbValue<'static>> = selection.ids.iter().filter_map(record::key_value).collect();

    let records: Vec<Record> = if ids.is_empty() {
        Vec::new()
    } else {
        record::table(resource.model_table())
            .filter(col(resource.primary_key()).is_in(ids))
            .get::<Record>()
            .await?
    };
    let allowed: Vec<Record> = records
        .into_iter()
        .map(|mut found| {
            normalize(resource.as_ref(), &mut found);
            found
        })
        .filter(|record| removal.allowed(resource.as_ref(), &viewer, &record.0))
        .collect();
    let count = atomic(
        panel,
        resource.as_ref(),
        removal.apply(resource.as_ref(), &viewer, &allowed),
    )
    .await?;

    let label = if count == 1 {
        resource.model_label()
    } else {
        resource.plural_model_label()
    };
    let locale = viewer.locale();
    let label = panel.translate(locale, &label, &[]);
    let label = if locale == "en" { label.to_lowercase() } else { label };
    let count_text = count.to_string();
    notify(panel.translate(
        locale,
        removal.bulk_message(),
        &[("count", &count_text), ("label", &label)],
    ))?;
    Ok(Redirect::to(panel.url(&[slug])))
}

/// `DELETE /{panel}/{resource}/{record}`: trash the record with soft deletes, else delete it.
pub async fn destroy(
    panel: CurrentPanel,
    Params((slug, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    remove_one(&panel, &slug, &id, &request, Removal::Delete).await
}

/// `POST /{panel}/{resource}/{record}/restore`
pub async fn restore(
    panel: CurrentPanel,
    Params((slug, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    remove_one(&panel, &slug, &id, &request, Removal::Restore).await
}

/// `DELETE /{panel}/{resource}/{record}/force`
pub async fn force_destroy(
    panel: CurrentPanel,
    Params((slug, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    remove_one(&panel, &slug, &id, &request, Removal::ForceDelete).await
}

/// `POST /{panel}/{resource}/bulk-delete`
pub async fn bulk_destroy(
    panel: CurrentPanel,
    Params(slug): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    remove_many(&panel, &slug, &request, Removal::Delete).await
}

/// `POST /{panel}/{resource}/bulk-restore`
pub async fn bulk_restore(
    panel: CurrentPanel,
    Params(slug): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    remove_many(&panel, &slug, &request, Removal::Restore).await
}

/// `POST /{panel}/{resource}/bulk-force-delete`
pub async fn bulk_force_destroy(
    panel: CurrentPanel,
    Params(slug): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    remove_many(&panel, &slug, &request, Removal::ForceDelete).await
}

/// `GET /{panel}/{resource}/{record}/revisions`
pub async fn revisions(
    panel: CurrentPanel,
    Params((slug, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    if let Some(schema) = find_dynamic(&panel, &slug).await? {
        return crate::dynamic::handle_revisions(&panel, &schema, &id, &request).await;
    }
    Err(laravel::abort(404))
}

/// `POST /{panel}/{resource}/{record}/revisions/{revision}/restore`
pub async fn restore_revision(
    panel: CurrentPanel,
    Params((slug, id, revision_id)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    if let Some(schema) = find_dynamic(&panel, &slug).await? {
        return crate::dynamic::handle_restore_revision(&panel, &schema, &id, &revision_id, &request).await;
    }
    Err(laravel::abort(404))
}

/// The action `name` in `scope` (`record`, `bulk`, or `header`), if `viewer` may see the list, with
/// the record a record action runs on: the one keyed `record_key`, which the action must show on.
pub(crate) async fn find_action(
    resource: &dyn Resource,
    viewer: &Viewer,
    scope: &str,
    name: &str,
    record_key: Option<&Value>,
) -> laravel::Result<(actions::Action, ActionScope, Option<Map<String, Value>>)> {
    deny(resource.can_view_any(viewer))?;
    let scope = match scope {
        "record" => ActionScope::Record,
        "bulk" => ActionScope::Bulk,
        "header" => ActionScope::Header,
        _ => return Err(laravel::abort(404)),
    };
    let table = resource.table(Table::make());
    let action = table.action(scope, name).or_abort(404)?.clone();
    if scope != ActionScope::Record {
        return Ok((action, scope, None));
    }
    let key = record_key.and_then(|key| match key {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    });
    let record = find_record(resource, &key.or_abort(404)?).await?;
    if !action.is_visible_for(&record.0) {
        return Err(laravel::abort(403));
    }
    Ok((action, scope, Some(record.0)))
}

/// `POST /{panel}/{resource}/actions/{scope}/{action}/form-state`: run a live field's
/// `after_state_updated` hook on the action form's values. The body names the record a record
/// action runs on as `_record`.
pub async fn action_form_state(
    panel: CurrentPanel,
    Params((slug, scope, name)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let body: Map<String, Value> = request.parse()?;
    let (action, _, _) = find_action(resource.as_ref(), &viewer, &scope, &name, body.get("_record")).await?;
    let Some(Value::Object(data)) = body.get("data") else {
        return Err(laravel::abort(422));
    };
    Ok(Json(live_changes(&action.form_schema(), false, &body, data)))
}

/// `POST /{panel}/{resource}/actions/{scope}/{action}`: run a custom action.
///
/// The body holds the action's form values, plus `_record` (the key a record action runs on) or
/// `_ids` (the keys a bulk action runs on).
pub async fn run_action(
    panel: CurrentPanel,
    Params((slug, scope, name)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    if let Some(schema) = find_dynamic(&panel, &slug).await? {
        return crate::dynamic::handle_run_action(&panel, &schema, &scope, &name, &request).await;
    }
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let locale = viewer.locale().to_owned();
    let mut data: Map<String, Value> = request.parse()?;
    let record_key = data.remove("_record");
    let selected = data.remove("_ids");
    let (action, scope, record) = find_action(resource.as_ref(), &viewer, &scope, &name, record_key.as_ref()).await?;

    let ids = match scope {
        ActionScope::Record => {
            let record = record.as_ref().or_abort(404)?;
            vec![record.get(resource.primary_key()).cloned().unwrap_or(Value::Null)]
        }
        ActionScope::Bulk => match selected {
            Some(Value::Array(ids)) if !ids.is_empty() => ids,
            _ => return Err(laravel::abort(422)),
        },
        ActionScope::Header => Vec::new(),
    };

    let form = action.form_schema();
    form.clean(&mut data);
    if let Some(checked) = wizard::check_step(&form, &mut data, resource.model_table(), None).await? {
        return Ok(checked);
    }
    form.validate(&data, resource.model_table(), None).await?;
    form.clear_hidden(false, &mut data);
    uploads::check(&form, false, &data, None, &request)?;
    let names: Vec<&str> = form.visible(false).map(|field| field.name()).collect();
    data.retain(|key, _| names.contains(&key.as_str()));

    if let Some(replica) = &action.replica {
        deny(scope == ActionScope::Record && resource.can_create(&viewer))?;
        let id = ids.first().cloned().unwrap_or(Value::Null);
        let copy = atomic(
            &panel,
            resource.as_ref(),
            crate::replicate::run(resource.as_ref(), replica, &id, data),
        )
        .await?;
        notify(panel.translate(&locale, &action.success_message(), &[]))?;
        let copy = match copy {
            Value::String(text) => text,
            other => other.to_string(),
        };
        let found = find_record(resource.as_ref(), &copy).await?;
        // On to the copy's edit form, where the user changes what sets it apart.
        return Ok(
            if permissions(resource.as_ref(), &viewer, Some(&found.0))["edit"] == true {
                Redirect::to(panel.url(&[&slug, &copy, "edit"])).into_response()
            } else {
                Redirect::back().into_response()
            },
        );
    }

    atomic(
        &panel,
        resource.as_ref(),
        action.run(
            resource.model_table(),
            resource.primary_key(),
            record,
            ids,
            data,
            viewer,
        ),
    )
    .await?;

    notify(panel.translate(&locale, &action.success_message(), &[]))?;
    Ok(Redirect::back().into_response())
}

#[laravel::query]
pub struct SearchQuery {
    #[default]
    q: String,
}

/// `GET /{panel}/search?q=`: records matching `q` in each resource's globally searchable
/// attributes, grouped by resource, linked to the pages the viewer may open.
pub async fn global_search(
    panel: CurrentPanel,
    Query(query): Query<SearchQuery>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let search = query.q.trim();
    let mut groups = Vec::new();
    if search.is_empty() {
        return Ok(Json(json!({ "results": groups })));
    }

    for resource in panel.resources() {
        let attributes = resource.globally_searchable_attributes();
        // A nested resource's records are only reached under their parent's.
        if attributes.is_empty() || resource.parent().is_some() || !resource.can_view_any(&viewer) {
            continue;
        }
        let details = resource.global_search_details();
        let title_column = resource.record_title_attribute().unwrap_or(attributes[0]);

        let mut columns: Vec<Column> = vec![TextColumn::make(title_column)];
        for name in attributes.iter().chain(details.iter().map(|(_, column)| column)) {
            if !columns.iter().any(|column| column.name == *name) {
                columns.push(TextColumn::make(*name));
            }
        }
        for column in &mut columns {
            column.searchable = attributes.contains(&column.name.as_str());
        }
        let table = Table::make().columns(columns);
        let filters = HashMap::new();
        let list = ListRequest {
            search,
            sort: None,
            filters: &filters,
            column_search: &filters,
            group: None,
        };
        let (builder, _) = query::build(resource.as_ref(), &table, &list);
        let rows = builder.limit(resource.global_search_limit()).get::<Record>().await?;

        let slug = resource.slug();
        let key = resource.primary_key();
        let mut items = Vec::new();
        for mut record in rows {
            query::rename(&mut record);
            let Some(id) = record.0.get(key).map(|id| match id {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            }) else {
                continue;
            };
            let url = if resource.can_view(&viewer, &record.0) {
                panel.url(&[&slug, &id])
            } else if resource.can_edit(&viewer, &record.0) {
                panel.url(&[&slug, &id, "edit"])
            } else {
                continue;
            };
            let text = |path: &str| {
                let mut current = record.0.get(path.split('.').next().unwrap_or_default());
                for part in path.split('.').skip(1) {
                    current = current.and_then(|value| value.get(part));
                }
                match current {
                    None | Some(Value::Null) => None,
                    Some(Value::String(text)) => Some(text.clone()),
                    Some(other) => Some(other.to_string()),
                }
            };
            let detail_values: Vec<Value> = details
                .iter()
                .filter_map(|(label, column)| text(column).map(|value| json!({ "label": label, "value": value })))
                .collect();
            items.push(json!({
                "title": text(title_column).unwrap_or_else(|| format!("{} #{id}", resource.model_label())),
                "details": detail_values,
                "url": url,
            }));
        }
        if !items.is_empty() {
            groups.push(json!({
                "label": resource.plural_model_label(),
                "icon": resource.navigation_icon(),
                "url": panel.url(&[&slug]),
                "items": items,
            }));
        }
    }
    Ok(Json(json!({ "results": groups })))
}

/// `GET /{panel}/{resource}/export`: the table's columns as CSV, for the rows the list shows
/// (search, filters, sort), or only the selected ones. A table that queues large exports queues
/// this one when it has more rows than that, and sends the user back to the list.
pub async fn export(
    panel: CurrentPanel,
    Params(slug): Params<String>,
    Query(query): Query<ListQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    deny(resource.can_view_any(&viewer))?;
    let table = resource.table(Table::make());
    deny(table.exportable)?;

    if let Some(limit) = table.queue_exports_over {
        let total = export_query(resource.as_ref(), &table, &query).count().await?;
        if total > limit {
            crate::exports::queue(&panel, &slug, &viewer, &query, total).await?;
            return Ok(Redirect::back().into_response());
        }
    }
    let columns = export_columns(&table);
    let mut csv = csv_header(&columns);
    for record in export_query(resource.as_ref(), &table, &query).get::<Record>().await? {
        csv.push_str(&csv_line(&columns, record));
    }
    let date = laravel::now().strftime("%Y-%m-%d").to_string();
    Ok(Download::new(format!("{slug}-{date}.csv"), csv)
        .content_type("text/csv; charset=utf-8")
        .into_response())
}

/// The rows an export holds: the list's, with its search, filters, and sort, or only the selected
/// ones.
pub(crate) fn export_query(resource: &dyn Resource, table: &Table, query: &ListQuery) -> laravel::db::Builder {
    let list = ListRequest {
        search: &query.search,
        sort: query
            .sort
            .clone()
            .map(|sort| (sort, query.direction.as_deref() == Some("desc"))),
        filters: &query.filters,
        column_search: &query.column_search,
        group: query.group(table),
    };
    let (mut builder, _) = query::build(resource, table, &list);
    if let Some(ids) = query.ids.as_deref().filter(|ids| !ids.is_empty()) {
        let keys: Vec<DbValue<'static>> = ids
            .split(',')
            .filter(|id| !id.is_empty())
            .map(record::key_from_str)
            .collect();
        let key = format!("{}.{}", resource.model_table(), resource.primary_key());
        builder = builder.filter(col(key).is_in(keys));
    }
    builder
}

/// The columns an export writes: images are files, not text a spreadsheet can show.
pub(crate) fn export_columns(table: &Table) -> Vec<&Column> {
    table
        .columns
        .iter()
        .filter(|column| column.image_disk().is_none())
        .collect()
}

/// The export's first line: the columns' labels.
pub(crate) fn csv_header(columns: &[&Column]) -> String {
    let header: Vec<String> = columns
        .iter()
        .map(|column| csv_field(&column.resolved_label()))
        .collect();
    format!("{}\r\n", header.join(","))
}

/// One record's line of an export.
pub(crate) fn csv_line(columns: &[&Column], mut record: Record) -> String {
    query::rename(&mut record);
    let line: Vec<String> = columns
        .iter()
        .map(|column| {
            let mut value = record.0.get(column.name.split('.').next().unwrap_or_default());
            for part in column.name.split('.').skip(1) {
                value = value.and_then(|value| value.get(part));
            }
            let text = match value {
                None | Some(Value::Null) => String::new(),
                Some(value) if column.is_boolean() => {
                    let truthy = matches!(value, Value::Bool(true)) || value.as_i64() == Some(1);
                    (if truthy { "Yes" } else { "No" }).to_owned()
                }
                Some(Value::String(text)) => text.clone(),
                Some(other) => other.to_string(),
            };
            csv_field(&text)
        })
        .collect();
    format!("{}\r\n", line.join(","))
}

/// One CSV field: quoted when it holds a comma, quote, or line break, and with a leading `'` when
/// it starts like a spreadsheet formula, so opening the file can't run it.
pub(crate) fn csv_field(text: &str) -> String {
    let text = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) && text.parse::<f64>().is_err() {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// `POST /{panel}/{resource}/reorder` with `ids` in their new order: give those records the same
/// set of positions they had, in the new order, so records on other pages keep their places.
pub async fn reorder(panel: CurrentPanel, Params(slug): Params<String>, request: Request) -> laravel::Result<Redirect> {
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let table = resource.table(Table::make());
    let column = table.reorder_column.clone().or_abort(404)?;
    deny(resource.can_view_any(&viewer) && resource.can_reorder(&viewer))?;

    let selection: BulkSelection = request.parse()?;
    let key = resource.primary_key();
    let ids: Vec<Value> = selection.ids;
    let keys: Vec<DbValue<'static>> = ids.iter().filter_map(record::key_value).collect();
    if keys.is_empty() {
        return Ok(Redirect::back());
    }
    let rows = record::table(resource.model_table())
        .select([key.to_owned(), column.clone()])
        .filter(col(key).is_in(keys))
        .get::<Record>()
        .await?;

    let mut positions: Vec<i64> = rows
        .iter()
        .filter_map(|row| row.0.get(&column).and_then(Value::as_i64))
        .collect();
    positions.sort_unstable();
    positions.dedup();
    if positions.len() != rows.len() {
        // Missing or repeated positions: number the records from the lowest one.
        let start = positions.first().copied().unwrap_or(1).max(1);
        positions = (start..start + rows.len() as i64).collect();
    }

    let found = |id: &Value| {
        rows.iter()
            .any(|row| row.0.get(key).is_some_and(|value| same_key(value, id)))
    };
    let ordered: Vec<&Value> = ids.iter().filter(|id| found(id)).collect();
    for (id, position) in ordered.into_iter().zip(positions) {
        if let Some(value) = record::key_value(id) {
            record::table(resource.model_table())
                .filter(col(key).eq(value))
                .update(Values::new().set(column.as_str(), position))
                .await?;
        }
    }
    Ok(Redirect::back())
}

/// Whether two JSON keys name the same record, as `3` and `"3"`.
fn same_key(left: &Value, right: &Value) -> bool {
    let text = |value: &Value| match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    text(left) == text(right)
}

#[cfg(test)]
mod tests {
    use super::csv_field;

    #[test]
    fn csv_fields_are_quoted_and_defused() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_field("=SUM(A1)"), "'=SUM(A1)");
        assert_eq!(csv_field("-12.5"), "-12.5");
        assert_eq!(csv_field("@cmd"), "'@cmd");
    }
}
