//! Saving one cell of an editable column: a [`ToggleColumn`](crate::tables::ToggleColumn),
//! [`SelectColumn`](crate::tables::SelectColumn), or [`TextInputColumn`](crate::tables::TextInputColumn).

use laravel::db::col;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, Rules};
use serde_json::{Map, Number, Value, json};

use crate::handlers::{deny, find, find_record, permissions};
use crate::panel::CurrentPanel;
use crate::params::Params;
use crate::record;
use crate::tables::{ColumnFormat, Table};

/// `PATCH /{panel}/{resource}/{record}/columns/{column}` with `{ "value": … }`: check the viewer
/// may edit the row, convert and validate the value, save it, and answer with the saved value.
pub async fn update(
    panel: CurrentPanel,
    Params((slug, id, name)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let resource = find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let current = find_record(resource.as_ref(), &id).await?;
    deny(resource.can_view_any(&viewer) && permissions(resource.as_ref(), &viewer, Some(&current.0))["edit"] == true)?;

    let table = resource.table(Table::make());
    let column = table
        .columns
        .iter()
        .find(|column| column.name == name && column.is_editable() && !column.name.contains('.'))
        .or_abort(404)?;

    let input: Map<String, Value> = request.parse()?;
    let given = input.get("value").cloned().unwrap_or(Value::Null);
    let locale = viewer.locale().to_owned();
    let invalid = |message: &str| -> laravel::Error {
        InvalidInput::new()
            .with(name.clone(), panel.translate(&locale, message, &[]))
            .into()
    };

    // Turn the value into the column's type before its rules run.
    let value = match column.format() {
        ColumnFormat::Toggle | ColumnFormat::Checkbox => match given {
            Value::Bool(flag) => Value::Bool(flag),
            _ => return Err(invalid("Choose on or off.")),
        },
        ColumnFormat::TextInput { input_type } if input_type == "number" => match &given {
            Value::Null => Value::Null,
            Value::Number(_) => given.clone(),
            Value::String(text) if text.trim().is_empty() => Value::Null,
            Value::String(text) => match text.trim().parse::<f64>() {
                Ok(number) if text.trim().parse::<i64>().is_ok() => json!(number as i64),
                Ok(number) => Number::from_f64(number).map_or(Value::Null, Value::Number),
                Err(_) => return Err(invalid("Enter a number.")),
            },
            _ => return Err(invalid("Enter a number.")),
        },
        ColumnFormat::Select { .. } if column.has_numeric_options() => match &given {
            Value::Null => Value::Null,
            Value::String(text) if text.is_empty() => Value::Null,
            Value::Number(_) => given.clone(),
            Value::String(text) => text.parse::<i64>().map_or_else(|_| given.clone(), |key| json!(key)),
            _ => return Err(invalid("Enter text.")),
        },
        ColumnFormat::TextInput { .. } | ColumnFormat::Select { .. } => match given {
            Value::Null => Value::Null,
            Value::String(text) if text.is_empty() => Value::Null,
            Value::String(text) => Value::String(text),
            Value::Number(number) => Value::String(number.to_string()),
            _ => return Err(invalid("Enter text.")),
        },
        _ => return Err(laravel::abort(404)),
    };

    let mut rules = column.rules.clone();
    if let Some(options) = column.select_options().await? {
        rules.push(column.option_rule(&options));
    }
    let mut data = Map::new();
    data.insert(name.clone(), value.clone());
    Rules::new()
        .field(name.clone(), rules)
        .nullable(name.clone())
        .validate(&data)
        .await?;

    let mut values = laravel::db::Values::new().set(name.as_str(), record::cast(&value));
    if resource.timestamps() {
        values = values.set("updated_at", record::now());
    }
    record::table(resource.model_table())
        .filter(col(resource.primary_key()).eq(record::key_from_str(&id)))
        .update(values)
        .await?;

    let saved = find_record(resource.as_ref(), &id).await?;
    resource.after_save(&saved.0, &viewer).await?;
    Ok(Json(
        json!({ "value": saved.0.get(&name).cloned().unwrap_or(Value::Null) }),
    ))
}
