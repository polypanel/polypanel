//! Relation managers: a table of an owner record's related records (its has-many relationship),
//! with a form to create, edit, and delete them, on the owner's edit and view pages.

use std::sync::Arc;

use laravel::db::{Values, col};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Map, Value, json};

use crate::auth::Viewer;
use crate::forms::Form;
use crate::handlers::{self, ListQuery};
use crate::panel::Panel;
use crate::pivots;
use crate::query::{self, ListRequest};
use crate::record::{self, Record};
use crate::relationships::BelongsTo;
use crate::resource::Resource;
use crate::tables::Table;
use crate::uploads::{self, UploadInput};

/// The records of another table that point to the owner record, such as a category's products.
/// Implement [`relationship`](Self::relationship), [`related_table`](Self::related_table),
/// [`foreign_key`](Self::foreign_key), [`form`](Self::form), and [`table`](Self::table); then
/// return it from [`Resource::relation_managers`].
///
/// ```ignore
/// use tram::prelude::*;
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

    /// The column of the related table that holds the owner's key, such as `category_id`.
    fn foreign_key(&self) -> &str;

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
    let mut query = record::table(related.model_table())
        .filter(col(related.primary_key()).eq(record::key_from_str(key)))
        .filter(col(related.0.foreign_key()).eq(foreign_key));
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
    panel: Inject<Panel>,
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
    };
    let (builder, (sort, descending)) = query::build(&related, &table, &list);
    let builder = builder.filter(col(format!("{}.{}", manager.related_table(), manager.foreign_key())).eq(owner_key));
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
    panel: Inject<Panel>,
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
    uploads::attach_urls(&uploads::form_files(&form), &mut values).await;
    Ok(Json(json!({ "record": values })))
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}`: create a related record that points to
/// the owner.
pub async fn store(
    panel: Inject<Panel>,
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
    handlers::deny(manager.can_create(&viewer, &owner.0))?;
    let related = Related(manager.clone());
    let form = related.form(Form::make());

    let mut input: Map<String, Value> = request.parse()?;
    form.validate(&input, related.model_table(), None).await?;
    form.clear_hidden(false, &mut input);
    uploads::check(&form, false, &input, None, &request)?;
    let mut values = record::values(form.visible(false), &input, false).await?;
    values = values.set(manager.foreign_key(), owner_key);
    if related.timestamps() {
        values = values.set("created_at", record::now()).set("updated_at", record::now());
    }
    let created = record::table(related.model_table())
        .insert_get_id(values, related.primary_key())
        .await?;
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
    Ok(Redirect::back())
}

/// `PUT /{panel}/{resource}/{record}/relations/{relation}/{related}`
pub async fn update(
    panel: Inject<Panel>,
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
    let found = find_related(&related, owner_key.clone(), &key).await?;
    handlers::deny(manager.can_edit(&viewer, &owner.0, &found.0))?;
    let form = related.form(Form::make());

    let mut input: Map<String, Value> = request.parse()?;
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
    Ok(Redirect::back())
}

/// `POST /{panel}/{resource}/{record}/relations/{relation}/upload`: store a file for one of the
/// relation manager form's upload fields.
pub async fn upload(
    panel: Inject<Panel>,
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

/// `GET /{panel}/{resource}/{record}/relations/{relation}/options/{field}`: the options of one
/// of the relation manager form's selects that match the search.
pub async fn options(
    panel: Inject<Panel>,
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
    panel: Inject<Panel>,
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

/// `DELETE /{panel}/{resource}/{record}/relations/{relation}/{related}`
pub async fn destroy(
    panel: Inject<Panel>,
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
