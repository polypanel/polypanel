//! Relation managers: a table of an owner record's related records (its has-many relationship),
//! with a form to create, edit, and delete them, on the owner's edit and view pages.

use std::sync::Arc;

use laravel::db::{Builder, Value as DbValue, Values, col};
use laravel::http::{IntoResponse, Response};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Map, Value, json};

use crate::auth::Viewer;
use crate::forms::Form;
use crate::handlers::{self, ListQuery};
use crate::panel::{CurrentPanel, Panel};
use crate::params::Params;
use crate::query::{self, ListRequest};
use crate::record::{self, Record};
use crate::relationships::BelongsTo;
use crate::resource::Resource;
use crate::tables::Table;
use crate::uploads::{self, UploadInput};
use crate::{pivots, wizard};

/// The records of another table that point to the owner record, such as a category's products.
/// Implement [`relationship`](Self::relationship), [`related_table`](Self::related_table),
/// [`foreign_key`](Self::foreign_key), [`form`](Self::form), and [`table`](Self::table); then
/// return it from [`Resource::relation_managers`].
///
/// ```ignore
/// use polypanel::prelude::*;
///
/// pub struct ProductsRelationManager;
///
/// impl RelationManager for ProductsRelationManager {
///     fn relationship(&self) -> &str {
///         "products"
///     }
///
///     fn related_table(&self) -> &str {
///         "products"
///     }
///
///     fn foreign_key(&self) -> &str {
///         "category_id"
///     }
///
///     fn form(&self, form: Form) -> Form {
///         form.schema([TextInput::make("name").required()])
///     }
///
///     fn table(&self, table: Table) -> Table {
///         table.columns([TextColumn::make("name").searchable()])
///     }
/// }
/// ```
pub trait RelationManager: Send + Sync + 'static {
    /// The relationship's name, such as `products`: the URL segment and the default title.
    fn relationship(&self) -> &str;

    /// The table the related records live in.
    fn related_table(&self) -> &str;

    /// The column of the related table that holds the owner's key, such as `category_id`. For a
    /// many-to-many relationship, the [pivot table](Self::pivot_table)'s column that holds it,
    /// such as `collection_id`.
    fn foreign_key(&self) -> &str;

    /// The pivot table of a many-to-many relationship, such as `collection_product`. The
    /// relation manager then lists the related records the pivot links to the owner, and can
    /// attach existing records and detach them.
    fn pivot_table(&self) -> Option<&str> {
        None
    }

    /// The pivot table's column that holds the related record's key: by default the related
    /// table's singular name and `_id`, such as `product_id`.
    fn related_pivot_key(&self) -> String {
        format!("{}_id", crate::singular(self.related_table()))
    }

    /// The related table's column that labels its records when attaching them.
    fn record_title_attribute(&self) -> &str {
        "name"
    }

    /// The form that creates and edits a related record. Leave the foreign key out: it's set to
    /// the owner's key.
    fn form(&self, form: Form) -> Form;

    fn table(&self, table: Table) -> Table;

    /// The heading above the table, such as "Products".
    fn title(&self) -> String {
        crate::headline(self.relationship())
    }

    /// One related record's label, such as "Product".
    fn model_label(&self) -> String {
        crate::headline(&crate::singular(self.relationship()))
    }

    /// Relationships of the related table, for its table's related columns and its form's selects.
    fn relations(&self) -> Vec<BelongsTo> {
        Vec::new()
    }

    fn primary_key(&self) -> &str {
        "id"
    }

    /// Whether the related table has `created_at` and `updated_at` columns to fill.
    fn timestamps(&self) -> bool {
        true
    }

    /// Whether the related table has a `deleted_at` column: deleting then trashes a record, and
    /// trashed records stay out of the table.
    fn soft_deletes(&self) -> bool {
        false
    }

    /// Whether `viewer` may add a record to `owner`'s relationship.
    fn can_create(&self, _viewer: &Viewer, _owner: &Map<String, Value>) -> bool {
        true
    }

    fn can_edit(&self, _viewer: &Viewer, _owner: &Map<String, Value>, _record: &Map<String, Value>) -> bool {
        true
    }

    fn can_delete(&self, _viewer: &Viewer, _owner: &Map<String, Value>, _record: &Map<String, Value>) -> bool {
        true
    }

    /// Whether `viewer` may link existing records to `owner`, through the pivot table.
    fn can_attach(&self, _viewer: &Viewer, _owner: &Map<String, Value>) -> bool {
        true
    }

    /// Whether `viewer` may unlink `record` from `owner`, keeping the record itself.
    fn can_detach(&self, _viewer: &Viewer, _owner: &Map<String, Value>, _record: &Map<String, Value>) -> bool {
        true
    }

    /// Whether a has-many relation manager can associate existing records with the owner, by
    /// setting their foreign key, and dissociate them, by clearing it. Records that belong to no
    /// owner (a `NULL` foreign key) are offered; the foreign key has to be nullable.
    fn associates(&self) -> bool {
        false
    }

    /// Whether `viewer` may associate existing records with `owner`.
    fn can_associate(&self, _viewer: &Viewer, _owner: &Map<String, Value>) -> bool {
        true
    }

    /// Whether `viewer` may dissociate `record` from `owner`, keeping the record itself.
    fn can_dissociate(&self, _viewer: &Viewer, _owner: &Map<String, Value>, _record: &Map<String, Value>) -> bool {
        true
    }
}

/// Whether the relation manager associates and dissociates: a has-many one that asks to.
fn associating(manager: &dyn RelationManager) -> bool {
    manager.associates() && manager.pivot_table().is_none()
}

/// The keys of the related records the pivot table links to the owner.
async fn attached(
    manager: &dyn RelationManager,
    pivot: &str,
    owner_key: DbValue<'static>,
) -> laravel::Result<Vec<DbValue<'static>>> {
    let column = manager.related_pivot_key();
    let rows = record::table(pivot)
        .select([column.as_str()])
        .filter(col(manager.foreign_key()).eq(owner_key))
        .get::<Record>()
        .await?;
    Ok(rows
        .iter()
        .filter_map(|row| row.0.get(&column).and_then(record::key_value))
        .collect())
}

/// Leave out the records attached to the owner.
async fn unattached(
    manager: &dyn RelationManager,
    pivot: &str,
    builder: Builder,
    owner_key: DbValue<'static>,
) -> laravel::Result<Builder> {
    let keys = attached(manager, pivot, owner_key).await?;
    // `NOT IN ()` isn't valid everywhere, and `NOT IN (NULL)` matches nothing.
    Ok(if keys.is_empty() {
        builder
    } else {
        builder.filter(col(manager.primary_key()).is_not_in(keys))
    })
}

/// Narrow a query on the related table (named `column_prefix`, or unqualified) to the owner's
/// records: those holding its key, or those the pivot links to it.
async fn owned(
    manager: &dyn RelationManager,
    builder: Builder,
    qualify: bool,
    owner_key: DbValue<'static>,
) -> laravel::Result<Builder> {
    let column = |name: &str| {
        if qualify {
            format!("{}.{name}", manager.related_table())
        } else {
            name.to_owned()
        }
    };
    Ok(match manager.pivot_table() {
        Some(pivot) => {
            let mut keys = attached(manager, pivot, owner_key).await?;
            if keys.is_empty() {
                // `IN ()` isn't valid everywhere; `IN (NULL)` matches nothing.
                keys.push(DbValue::BigInteger(None));
            }
            builder.filter(col(column(manager.primary_key())).is_in(keys))
        }
        None => builder.filter(col(column(manager.foreign_key())).eq(owner_key)),
    })
}

/// A relation manager seen as a resource over the related table, so the list query, validation,
/// and record helpers work on it unchanged.
struct Related(Arc<dyn RelationManager>);

impl Resource for Related {
    fn model_table(&self) -> &str {
        self.0.related_table()
    }

    fn form(&self, form: Form) -> Form {
        self.0.form(form)
    }

    fn table(&self, table: Table) -> Table {
        self.0.table(table)
    }

    fn relations(&self) -> Vec<BelongsTo> {
        self.0.relations()
    }

    fn slug(&self) -> String {
        self.0.relationship().to_owned()
    }

    fn model_label(&self) -> String {
        self.0.model_label()
    }

    fn plural_model_label(&self) -> String {
        self.0.title()
    }

    fn primary_key(&self) -> &str {
        self.0.primary_key()
    }

    fn timestamps(&self) -> bool {
        self.0.timestamps()
    }

    fn soft_deletes(&self) -> bool {
        self.0.soft_deletes()
    }
}

/// The owner's relation managers as page props: what each shows and what the viewer may do.
pub(crate) async fn props(
    panel: &Panel,
    resource: &dyn Resource,
    viewer: &Viewer,
    owner: &Record,
    id: &str,
    editable: bool,
) -> laravel::Result<Vec<Value>> {
    let mut managers = Vec::new();
    for manager in resource.relation_managers() {
        let related = Related(manager.clone());
        let mut table = related.table(Table::make()).to_json().await?;
        // Their header and row actions belong to a resource page, not here.
        for key in ["actions", "bulkActions", "headerActions"] {
            table[key] = json!([]);
        }
        table["bulkDelete"] = json!(false);
        table["exportable"] = json!(false);
        table["reorderColumn"] = Value::Null;
        let form = related.form(Form::make());
        let defaults: Map<String, Value> = form
            .visible(false)
            .map(|field| (field.name.clone(), field.empty_value()))
            .collect();
        managers.push(json!({
            "name": manager.relationship(),
            "title": manager.title(),
            "label": manager.model_label(),
            "primaryKey": manager.primary_key(),
            "url": panel.url(&[&resource.slug(), id, "relations", manager.relationship()]),
            "canCreate": editable && manager.can_create(viewer, &owner.0),
            "pivot": manager.pivot_table().is_some(),
            "canAttach": editable && manager.pivot_table().is_some() && manager.can_attach(viewer, &owner.0),
            "canAssociate": editable && associating(manager.as_ref()) && manager.can_associate(viewer, &owner.0),
            "form": form.to_json(false).await?,
            "editForm": form.to_json(true).await?,
            "defaults": defaults,
            "table": table,
        }));
    }
    Ok(managers)
}

/// What a relation manager's URL names: the owner record, its key, and the relation manager.
struct Target {
    owner: Record,
    owner_key: laravel::db::Value<'static>,
    manager: Arc<dyn RelationManager>,
    /// Whether the viewer may edit the owner, and so change its related records.
    editable: bool,
}

/// Resolve a relation manager's URL, after checking that `viewer` may see the owner (or edit it,
/// with `edit`).
async fn resolve(
    panel: &Panel,
    (slug, id, relationship): (&str, &str, &str),
    viewer: &Viewer,
    edit: bool,
) -> laravel::Result<Target> {
    let resource = handlers::find(panel, slug)?;
    let owner = handlers::find_record(resource.as_ref(), id).await?;
    let can = handlers::permissions(resource.as_ref(), viewer, Some(&owner.0));
    let editable = can["edit"] == true;
    handlers::deny(editable || (!edit && can["view"] == true))?;
    let manager = resource
        .relation_managers()
        .into_iter()
        .find(|manager| manager.relationship() == relationship)
        .or_abort(404)?;
    let owner_key = owner
        .0
        .get(resource.primary_key())
        .and_then(record::key_value)
        .or_abort(404)?;
    Ok(Target {
        owner,
        owner_key,
        manager,
        editable,
    })
}

/// The related record with key `related`, if it belongs to the owner.
async fn find_related(
    related: &Related,
    foreign_key: laravel::db::Value<'static>,
    key: &str,
) -> laravel::Result<Record> {
    let query = record::table(related.model_table()).filter(col(related.primary_key()).eq(record::key_from_str(key)));
    let mut query = owned(related.0.as_ref(), query, false, foreign_key).await?;
    if related.soft_deletes() {
        query = query.filter(col("deleted_at").is_null());
    }
    let mut found = query.first::<Record>().await?.or_abort(404)?;
    handlers::normalize(related, &mut found);
    Ok(found)
}

/// `GET /{panel}/{resource}/{record}/relations/{relation}`: a page of the related records as JSON,
/// searched, filtered, and sorted like a resource's list.
pub async fn index(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    Query(query): Query<ListQuery>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        editable,
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, false).await?;
    let related = Related(manager.clone());
    let table = related.table(Table::make());
    let images = handlers::image_columns(&table);

    let list = ListRequest {
        search: &query.search,
        sort: query
            .sort
            .clone()
            .map(|sort| (sort, query.direction.as_deref() == Some("desc"))),
        filters: &query.filters,
        column_search: &query.column_search,
        // Relation manager tables aren't grouped.
        group: None,
    };
    let (builder, (sort, descending)) = query::build(&related, &table, &list);
    let builder = owned(manager.as_ref(), builder, true, owner_key).await?;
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
                uploads::attach_urls(&images, &mut record.0).await;
                let can = json!({
                    "edit": editable && manager.can_edit(&viewer, &owner.0, &record.0),
                    "delete": editable && manager.can_delete(&viewer, &owner.0, &record.0),
                    "detach": editable
                        && manager.pivot_table().is_some()
                        && manager.can_detach(&viewer, &owner.0, &record.0),
                    "dissociate": editable
                        && associating(manager.as_ref())
                        && manager.can_dissociate(&viewer, &owner.0, &record.0),
                });
                record.0.insert("_can".to_owned(), can);
                *map = record.0;
            }
        }
    }

    Ok(Json(json!({
        "records": records,
        "query": {
            "search": query.search,
            "sort": sort,
            "direction": if descending { "desc" } else { "asc" },
            "perPage": per_page,
            "filters": query.filters,
        },
    })))
}

/// `GET /{panel}/{resource}/{record}/relations/{relation}/{related}`: the edit form's values for a
/// related record, as JSON.
pub async fn show(
    panel: CurrentPanel,
    Params((slug, id, relationship, key)): Params<(String, String, String, String)>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let related = Related(manager.clone());
    let mut found = find_related(&related, owner_key, &key).await?;
    handlers::deny(manager.can_edit(&viewer, &owner.0, &found.0))?;
    let form = related.form(Form::make());
    pivots::load(&form, related.model_table(), record::key_from_str(&key), &mut found.0).await?;
    let mut values = handlers::form_values(&form, &mut found, related.primary_key());
    uploads::attach_form_urls(&form, &mut values).await;
    Ok(Json(json!({ "record": values })))
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}`: create a related record that points to
/// the owner.
pub async fn store(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    handlers::deny(manager.can_create(&viewer, &owner.0))?;
    let related = Related(manager.clone());
    let form = related.form(Form::make());

    let mut input: Map<String, Value> = request.parse()?;
    form.clean(&mut input);
    if let Some(checked) = wizard::check_step(&form, &mut input, related.model_table(), None).await? {
        return Ok(checked);
    }
    form.validate(&input, related.model_table(), None).await?;
    form.clear_hidden(false, &mut input);
    uploads::check(&form, false, &input, None, &request)?;
    let mut values = record::values(form.visible(false), &input, false).await?;
    if manager.pivot_table().is_none() {
        values = values.set(manager.foreign_key(), owner_key.clone());
    }
    if related.timestamps() {
        values = values.set("created_at", record::now()).set("updated_at", record::now());
    }
    let created = record::table(related.model_table())
        .insert_get_id(
            crate::tenancy::owned(values, related.model_table()),
            related.primary_key(),
        )
        .await?;
    // A new record of a many-to-many relationship is linked to the owner.
    if let Some(pivot) = manager.pivot_table() {
        record::table(pivot)
            .insert(
                Values::new()
                    .set(manager.foreign_key(), owner_key)
                    .set(manager.related_pivot_key().as_str(), DbValue::BigInteger(Some(created))),
            )
            .await?;
    }
    pivots::sync(
        &form,
        false,
        related.model_table(),
        laravel::db::Value::BigInteger(Some(created)),
        &input,
    )
    .await?;

    handlers::notify(handlers::say(
        &panel,
        &viewer,
        ":label created.",
        &related.model_label(),
        None,
    ))?;
    Ok(Redirect::back().into_response())
}

/// `PUT /{panel}/{resource}/{record}/relations/{relation}/{related}`
pub async fn update(
    panel: CurrentPanel,
    Params((slug, id, relationship, key)): Params<(String, String, String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let related = Related(manager.clone());
    let found = find_related(&related, owner_key.clone(), &key).await?;
    handlers::deny(manager.can_edit(&viewer, &owner.0, &found.0))?;
    let form = related.form(Form::make());

    let mut input: Map<String, Value> = request.parse()?;
    form.clean(&mut input);
    if let Some(checked) = wizard::check_step(
        &form,
        &mut input,
        related.model_table(),
        Some(&Value::String(key.clone())),
    )
    .await?
    {
        return Ok(checked);
    }
    form.validate(&input, related.model_table(), Some(&Value::String(key.clone())))
        .await?;
    form.clear_hidden(true, &mut input);
    uploads::check(&form, true, &input, Some(&found.0), &request)?;
    let mut values = record::values(form.visible(true), &input, true).await?;
    if related.timestamps() {
        values = values.set("updated_at", record::now());
    }
    record::table(related.model_table())
        .filter(col(related.primary_key()).eq(record::key_from_str(&key)))
        .update(values)
        .await?;
    pivots::sync(&form, true, related.model_table(), record::key_from_str(&key), &input).await?;
    let saved = find_related(&related, owner_key, &key).await?;
    uploads::clean_up(&form, &found.0, &saved.0).await;

    handlers::notify(handlers::say(
        &panel,
        &viewer,
        ":label saved.",
        &related.model_label(),
        None,
    ))?;
    Ok(Redirect::back().into_response())
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}/upload`: store a file for one of the
/// relation manager form's upload fields.
pub async fn upload(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    input: ValidRequest<UploadInput>,
) -> laravel::Result<Json<Value>> {
    let request = input.request();
    let viewer = panel.viewer(request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let related = Related(manager.clone());
    let editing = match &input.record {
        None => {
            handlers::deny(manager.can_create(&viewer, &owner.0))?;
            false
        }
        Some(key) => {
            let found = find_related(&related, owner_key, key).await?;
            handlers::deny(manager.can_edit(&viewer, &owner.0, &found.0))?;
            true
        }
    };
    let form = related.form(Form::make());
    Ok(Json(
        uploads::store(&form, editing, &input.field, &input.file, request).await?,
    ))
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}/form-state`: run a live field's
/// `after_state_updated` hook on the relation manager form's values.
pub async fn form_state(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let related = Related(manager.clone());
    let body: Map<String, Value> = request.parse()?;
    let editing = match body.get("record") {
        Some(Value::Null) | None => {
            handlers::deny(manager.can_create(&viewer, &owner.0))?;
            false
        }
        Some(key) => {
            let key = match key {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let found = find_related(&related, owner_key, &key).await?;
            handlers::deny(manager.can_edit(&viewer, &owner.0, &found.0))?;
            true
        }
    };
    let Some(Value::Object(data)) = body.get("data") else {
        return Err(laravel::abort(422));
    };
    let form = related.form(Form::make());
    Ok(Json(handlers::live_changes(&form, editing, &body, data)))
}

/// `GET /{panel}/{resource}/{record}/relations/{relation}/options/{field}`: the options of one
/// of the relation manager form's selects that match the search.
pub async fn options(
    panel: CurrentPanel,
    Params((slug, id, relationship, name)): Params<(String, String, String, String)>,
    Query(query): Query<crate::options::OptionsQuery>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let related = Related(manager.clone());
    let editing = match &query.record {
        None => {
            handlers::deny(manager.can_create(&viewer, &owner.0))?;
            false
        }
        Some(key) => {
            let found = find_related(&related, owner_key, key).await?;
            handlers::deny(manager.can_edit(&viewer, &owner.0, &found.0))?;
            true
        }
    };
    let form = related.form(Form::make());
    Ok(Json(crate::options::search(&form, editing, &name, &query).await?))
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}/options/{field}`: create a related row
/// from one of the relation manager form's selects, and answer with it as an option.
pub async fn create_option(
    panel: CurrentPanel,
    Params((slug, id, relationship, name)): Params<(String, String, String, String)>,
    Query(query): Query<crate::options::OptionsQuery>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let related = Related(manager.clone());
    let editing = match &query.record {
        None => {
            handlers::deny(manager.can_create(&viewer, &owner.0))?;
            false
        }
        Some(key) => {
            let found = find_related(&related, owner_key, key).await?;
            handlers::deny(manager.can_edit(&viewer, &owner.0, &found.0))?;
            true
        }
    };
    let form = related.form(Form::make());
    let input: Map<String, Value> = request.parse()?;
    Ok(Json(
        crate::options::create(&panel, &viewer, &form, editing, &name, &query, &input).await?,
    ))
}

/// The related records a request to attach or detach names.
#[laravel::input]
pub struct Selection {
    records: Vec<Value>,
}

/// A notification for `count` records: `one` with the singular label, else `many` with the plural.
fn counted(panel: &Panel, viewer: &Viewer, manager: &dyn RelationManager, count: u64, one: &str, many: &str) -> String {
    let locale = viewer.locale();
    let (message, label) = if count == 1 {
        (one, manager.model_label())
    } else {
        (many, manager.title())
    };
    let label = panel.translate(locale, &label, &[]);
    let label = if locale == "en" { label.to_lowercase() } else { label };
    panel.translate(locale, message, &[("label", &label), ("count", &count.to_string())])
}

/// The pivot table of the relation manager, or 404 for one that isn't many-to-many.
fn pivot_of(manager: &dyn RelationManager) -> laravel::Result<&str> {
    manager.pivot_table().or_abort(404)
}

/// `GET /{panel}/{resource}/{record}/relations/{relation}/attachable`: up to 50 records of the
/// related table that aren't attached to the owner (for a has-many relation manager that
/// associates, that belong to no owner) and whose title matches `search`, as options.
pub async fn attachable(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    Query(query): Query<crate::options::OptionsQuery>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let title = manager.record_title_attribute();
    let key = manager.primary_key();
    let builder = record::table(manager.related_table())
        .select([key, title])
        .order_by(col(title).asc())
        .limit(50);
    let mut builder = if associating(manager.as_ref()) {
        // Has-many: records that belong to no owner.
        handlers::deny(manager.can_associate(&viewer, &owner.0))?;
        builder.filter(col(manager.foreign_key()).is_null())
    } else {
        let pivot = pivot_of(manager.as_ref())?;
        handlers::deny(manager.can_attach(&viewer, &owner.0))?;
        unattached(manager.as_ref(), pivot, builder, owner_key).await?
    };
    if !query.search.trim().is_empty() {
        builder = builder.filter(col(title).contains(query.search.trim()));
    }
    if let Some(values) = &query.values {
        let keys: Vec<DbValue<'static>> = values.split(',').map(|key| record::key_from_str(key.trim())).collect();
        builder = builder.filter(col(key).is_in(keys));
    }
    if manager.soft_deletes() {
        builder = builder.filter(col("deleted_at").is_null());
    }
    let text = |value: Option<&Value>| match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    let options: Vec<Value> = builder
        .get::<Record>()
        .await?
        .iter()
        .map(|row| json!({ "value": text(row.0.get(key)), "label": text(row.0.get(title)) }))
        .collect();
    Ok(Json(json!({ "options": options })))
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}/attach`: link existing related
/// records to the owner through the pivot table.
pub async fn attach(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let pivot = pivot_of(manager.as_ref())?;
    handlers::deny(manager.can_attach(&viewer, &owner.0))?;
    let selection: Selection = request.parse()?;
    let wanted: Vec<DbValue<'static>> = selection.records.iter().filter_map(record::key_value).collect();
    if wanted.is_empty() {
        let mut errors = laravel::validation::InvalidInput::new();
        errors.add("records", "Choose at least one record.");
        return Err(errors.into());
    }

    // Only records that exist and aren't attached yet.
    let query = record::table(manager.related_table())
        .select([manager.primary_key()])
        .filter(col(manager.primary_key()).is_in(wanted));
    let mut query = unattached(manager.as_ref(), pivot, query, owner_key.clone()).await?;
    if manager.soft_deletes() {
        query = query.filter(col("deleted_at").is_null());
    }
    let rows: Vec<Values> = query
        .get::<Record>()
        .await?
        .iter()
        .filter_map(|row| row.0.get(manager.primary_key()).and_then(record::key_value))
        .map(|key| {
            Values::new()
                .set(manager.foreign_key(), owner_key.clone())
                .set(manager.related_pivot_key().as_str(), key)
        })
        .collect();
    let count = rows.len() as u64;
    if !rows.is_empty() {
        record::table(pivot).insert(rows).await?;
    }

    handlers::notify(counted(
        &panel,
        &viewer,
        manager.as_ref(),
        count,
        ":label attached.",
        "Attached :count :label.",
    ))?;
    Ok(Redirect::back())
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}/detach`: unlink related records from
/// the owner, keeping the records themselves.
pub async fn detach(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let pivot = pivot_of(manager.as_ref())?;
    let related = Related(manager.clone());
    let selection: Selection = request.parse()?;
    let mut keys = Vec::new();
    for key in &selection.records {
        let text = match key {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let found = find_related(&related, owner_key.clone(), &text).await?;
        handlers::deny(manager.can_detach(&viewer, &owner.0, &found.0))?;
        keys.extend(found.0.get(manager.primary_key()).and_then(record::key_value));
    }
    let count = if keys.is_empty() {
        0
    } else {
        record::table(pivot)
            .filter(col(manager.foreign_key()).eq(owner_key))
            .filter(col(manager.related_pivot_key()).is_in(keys))
            .delete()
            .await?
    };

    handlers::notify(counted(
        &panel,
        &viewer,
        manager.as_ref(),
        count,
        ":label detached.",
        "Detached :count :label.",
    ))?;
    Ok(Redirect::back())
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}/associate`: point existing related
/// records that belong to no owner at this one.
pub async fn associate(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    if !associating(manager.as_ref()) {
        return Err(laravel::abort(404));
    }
    handlers::deny(manager.can_associate(&viewer, &owner.0))?;
    let selection: Selection = request.parse()?;
    let wanted: Vec<DbValue<'static>> = selection.records.iter().filter_map(record::key_value).collect();
    if wanted.is_empty() {
        let mut errors = laravel::validation::InvalidInput::new();
        errors.add("records", "Choose at least one record.");
        return Err(errors.into());
    }
    // Only records that belong to no owner yet.
    let mut query = record::table(manager.related_table())
        .filter(col(manager.primary_key()).is_in(wanted))
        .filter(col(manager.foreign_key()).is_null());
    if manager.soft_deletes() {
        query = query.filter(col("deleted_at").is_null());
    }
    let mut values = Values::new().set(manager.foreign_key(), owner_key);
    if manager.timestamps() {
        values = values.set("updated_at", record::now());
    }
    let count = query.update(values).await?;

    handlers::notify(counted(
        &panel,
        &viewer,
        manager.as_ref(),
        count,
        ":label associated.",
        "Associated :count :label.",
    ))?;
    Ok(Redirect::back())
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}/dissociate`: clear the foreign key of
/// related records, keeping the records themselves.
pub async fn dissociate(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    if !associating(manager.as_ref()) {
        return Err(laravel::abort(404));
    }
    let related = Related(manager.clone());
    let selection: Selection = request.parse()?;
    let mut keys = Vec::new();
    for key in &selection.records {
        let text = match key {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let found = find_related(&related, owner_key.clone(), &text).await?;
        handlers::deny(manager.can_dissociate(&viewer, &owner.0, &found.0))?;
        keys.extend(found.0.get(manager.primary_key()).and_then(record::key_value));
    }
    let count = if keys.is_empty() {
        0
    } else {
        let mut values = Values::new().set(manager.foreign_key(), DbValue::BigInteger(None));
        if manager.timestamps() {
            values = values.set("updated_at", record::now());
        }
        record::table(manager.related_table())
            .filter(col(manager.foreign_key()).eq(owner_key))
            .filter(col(manager.primary_key()).is_in(keys))
            .update(values)
            .await?
    };

    handlers::notify(counted(
        &panel,
        &viewer,
        manager.as_ref(),
        count,
        ":label dissociated.",
        "Dissociated :count :label.",
    ))?;
    Ok(Redirect::back())
}

/// `DELETE /{panel}/{resource}/{record}/relations/{relation}/{related}`
pub async fn destroy(
    panel: CurrentPanel,
    Params((slug, id, relationship, key)): Params<(String, String, String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    let viewer = panel.viewer(&request).await?;
    let Target {
        owner,
        owner_key,
        manager,
        ..
    } = resolve(&panel, (&slug, &id, &relationship), &viewer, true).await?;
    let related = Related(manager.clone());
    let found = find_related(&related, owner_key, &key).await?;
    handlers::deny(manager.can_delete(&viewer, &owner.0, &found.0))?;

    let query = record::table(related.model_table()).filter(col(related.primary_key()).eq(record::key_from_str(&key)));
    if related.soft_deletes() {
        query.update(Values::new().set("deleted_at", record::now())).await?;
    } else {
        let form = related.form(Form::make());
        pivots::detach_all(&form, related.model_table(), &[record::key_from_str(&key)]).await?;
        if let Some(pivot) = manager.pivot_table() {
            record::table(pivot)
                .filter(col(manager.related_pivot_key()).eq(record::key_from_str(&key)))
                .delete()
                .await?;
        }
        query.delete().await?;
    }

    handlers::notify(handlers::say(
        &panel,
        &viewer,
        ":label deleted.",
        &related.model_label(),
        None,
    ))?;
    Ok(Redirect::back())
}
