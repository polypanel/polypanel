//! Options for searchable selects: the browser asks for those matching what the user types, and
//! for the labels of the values a form starts with.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::forms::{FieldKind, Form, SelectOption};
use crate::handlers;
use crate::panel::Panel;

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
}

/// `GET /{panel}/{resource}/options/{field}`: the options of one of the resource form's selects
/// that match `search`, as `{ "options": [{ "value", "label" }] }`.
pub async fn index(
    panel: Inject<Panel>,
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

/// The options of the form's select `name` that match the query.
pub(crate) async fn search(form: &Form, editing: bool, name: &str, query: &OptionsQuery) -> laravel::Result<Value> {
    let field = form
        .visible(editing)
        .find(|field| field.name() == name && field.kind() == FieldKind::Select)
        .or_abort(404)?;
    let keys: Option<Vec<String>> = query.values.as_ref().map(|values| {
        values
            .split(',')
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(str::to_owned)
            .collect()
    });
    let parent = query.parent.as_deref().filter(|parent| !parent.is_empty());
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
