//! Options for searchable selects: the browser asks for those matching what the user types, and
//! for the labels of the values a form starts with.

use laravel::db::col;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::forms::{Field, FieldKind, Form, SelectOption};
use crate::handlers;
use crate::panel::{CurrentPanel, Panel};
use crate::params::Params;
use crate::record::{self, Record};

/// What a searchable select asks for.
#[laravel::query]
pub struct OptionsQuery {
    /// What the user typed.
    #[default]
    pub(crate) search: String,
    /// Keys, separated by commas: answer with these options only, to label a form's values.
    pub(crate) values: Option<String>,
    /// The value of the field a dependent select depends on.
    pub(crate) parent: Option<String>,
    /// The key of the record being edited, if any.
    pub(crate) record: Option<String>,
    /// Answer a table select's modal: a page of rows with their columns.
    pub(crate) table: Option<String>,
    /// The page of rows a table select's modal shows.
    pub(crate) page: Option<u64>,
}

/// `GET /{panel}/{resource}/options/{field}`: the options of one of the resource form's selects
/// that match `search`, as `{ "options": [{ "value", "label" }] }`.
pub async fn index(
    panel: CurrentPanel,
    Params((slug, name)): Params<(String, String)>,
    Query(query): Query<OptionsQuery>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let resource = handlers::find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let editing = match &query.record {
        None => {
            handlers::deny(resource.can_create(&viewer))?;
            false
        }
        Some(id) => {
            let current = handlers::find_record(resource.as_ref(), id).await?;
            handlers::deny(handlers::permissions(resource.as_ref(), &viewer, Some(&current.0))["edit"] == true)?;
            true
        }
    };
    let form = resource.form(Form::make());
    Ok(Json(search(&form, editing, &name, &query).await?))
}

/// `POST /{panel}/{resource}/options/{field}`: create a related row from the select's create
/// option form, and answer with it as an option: `{ "option": { "value", "label" } }`.
pub async fn store(
    panel: CurrentPanel,
    Params((slug, name)): Params<(String, String)>,
    Query(query): Query<OptionsQuery>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let resource = handlers::find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let editing = match &query.record {
        None => {
            handlers::deny(resource.can_create(&viewer))?;
            false
        }
        Some(id) => {
            let current = handlers::find_record(resource.as_ref(), id).await?;
            handlers::deny(handlers::permissions(resource.as_ref(), &viewer, Some(&current.0))["edit"] == true)?;
            true
        }
    };
    let form = resource.form(Form::make());
    let input: Map<String, Value> = request.parse()?;
    Ok(Json(
        create(&panel, &viewer, &form, editing, &name, &query, &input).await?,
    ))
}

/// Create a row of the related table of the form's select `name` from `input`, through the
/// select's create option form.
pub(crate) async fn create(
    panel: &Panel,
    viewer: &crate::auth::Viewer,
    form: &Form,
    editing: bool,
    name: &str,
    query: &OptionsQuery,
    input: &Map<String, Value>,
) -> laravel::Result<Value> {
    let field = select(form, editing, name)?;
    let source = field.relationship.as_ref().or_abort(404)?;
    if field.create_option_form.is_empty() {
        return Err(laravel::abort(404));
    }
    // A resource over the related table has its say, and its timestamps.
    let owner = panel
        .resources()
        .iter()
        .find(|resource| resource.model_table() == source.table);
    if let Some(owner) = owner {
        handlers::deny(owner.can_create(viewer))?;
    }

    let create = Form::make().schema(field.create_option_form.clone());
    let mut input = input.clone();
    create.clean(&mut input);
    create.validate(&input, &source.table, None).await?;
    create.clear_hidden(false, &mut input);
    let mut values = record::values(create.visible(false), &input, false).await?;
    // A dependent select's new option belongs to the parent field's value.
    if let (Some(column), Some(parent)) = (
        &source.parent,
        query.parent.as_deref().filter(|parent| !parent.is_empty()),
    ) {
        values = values.set(column.as_str(), record::key_from_str(parent));
    }
    if owner.is_some_and(|owner| owner.timestamps()) {
        values = values.set("created_at", record::now()).set("updated_at", record::now());
    }
    let id = record::table(&source.table)
        .insert_get_id(crate::tenancy::owned(values, &source.table), &source.key)
        .await?;
    let row = record::table(&source.table)
        .filter(col(source.key.clone()).eq(id))
        .first::<Record>()
        .await?
        .or_abort(500)?;
    let text = |value: Option<&Value>| match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    Ok(json!({
        "option": { "value": text(row.0.get(&source.key)), "label": text(row.0.get(&source.title)) },
    }))
}

/// The select at `name`, a field's name or its path through repeaters and blocks.
fn select<'a>(form: &'a Form, editing: bool, name: &str) -> laravel::Result<&'a Field> {
    form.field_at(editing, name)
        .filter(|field| field.kind() == FieldKind::Select)
        .or_abort(404)
}

/// The options of the form's select `name` that match the query.
pub(crate) async fn search(form: &Form, editing: bool, name: &str, query: &OptionsQuery) -> laravel::Result<Value> {
    let field = select(form, editing, name)?;
    let keys: Option<Vec<String>> = query.values.as_ref().map(|values| {
        values
            .split(',')
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(str::to_owned)
            .collect()
    });
    let parent = query.parent.as_deref().filter(|parent| !parent.is_empty());
    if query.table.is_some() {
        let source = field
            .relationship
            .as_ref()
            .filter(|_| !field.table_columns.is_empty())
            .or_abort(404)?;
        let columns: Vec<String> = field.table_columns.iter().map(|column| column.name.clone()).collect();
        return source
            .table_page(
                &query.search,
                parent.filter(|_| field.depends_on.is_some()),
                &columns,
                query.page.unwrap_or(1),
            )
            .await;
    }
    let options = match &field.relationship {
        Some(source) => {
            source
                .search(
                    &query.search,
                    parent.filter(|_| field.depends_on.is_some()),
                    keys.as_deref(),
                )
                .await?
        }
        None => filter(&field.options, &query.search, parent, keys.as_deref()),
    };
    Ok(json!({ "options": options }))
}

fn filter(options: &[SelectOption], term: &str, parent: Option<&str>, keys: Option<&[String]>) -> Vec<SelectOption> {
    let term = term.trim().to_lowercase();
    options
        .iter()
        .filter(|option| term.is_empty() || option.label.to_lowercase().contains(&term))
        .filter(|option| match (parent, &option.parent) {
            (Some(parent), Some(own)) => own == parent,
            _ => true,
        })
        .filter(|option| keys.is_none_or(|keys| keys.contains(&option.value)))
        .take(50)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_options_filter_by_label_parent_and_key() {
        let options = vec![
            SelectOption {
                value: "cairo".into(),
                label: "Cairo".into(),
                parent: Some("EG".into()),
            },
            SelectOption {
                value: "giza".into(),
                label: "Giza".into(),
                parent: Some("EG".into()),
            },
            SelectOption {
                value: "riyadh".into(),
                label: "Riyadh".into(),
                parent: Some("SA".into()),
            },
        ];
        let values = |found: Vec<SelectOption>| found.into_iter().map(|option| option.value).collect::<Vec<_>>();
        assert_eq!(values(filter(&options, "AI", None, None)), ["cairo"]);
        assert_eq!(values(filter(&options, "", Some("EG"), None)), ["cairo", "giza"]);
        assert_eq!(values(filter(&options, "", None, Some(&["riyadh".into()]))), ["riyadh"]);
    }
}
