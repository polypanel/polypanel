//! Rows read and written without a compile-time struct, as JSON objects.

use std::borrow::Cow;

use laravel::db::{self, AnyRow, FromRow, Value as DbValue, Values};
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Map, Number, Value};

use crate::forms::{Field, FieldKind};

/// One row as a JSON object, decoding each column into the first JSON type that fits it.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(transparent)]
pub struct Record(pub Map<String, Value>);

impl FromRow for Record {
    fn from_row(row: &AnyRow) -> laravel::Result<Self> {
        let mut map = Map::new();
        for name in row.column_names() {
            map.insert(name.to_owned(), decode(row, name));
        }
        Ok(Self(map))
    }
}

fn decode(row: &AnyRow, name: &str) -> Value {
    if let Ok(value) = row.try_get::<Option<i64>>(name) {
        return value.map_or(Value::Null, Value::from);
    }
    if let Ok(value) = row.try_get::<Option<f64>>(name) {
        return value.and_then(Number::from_f64).map_or(Value::Null, Value::Number);
    }
    if let Ok(value) = row.try_get::<Option<bool>>(name) {
        return value.map_or(Value::Null, Value::Bool);
    }
    if let Ok(value) = row.try_get::<Option<String>>(name) {
        return value.map_or(Value::Null, Value::String);
    }
    if let Ok(value) = row.try_get::<Option<Timestamp>>(name) {
        return value.map_or(Value::Null, |value| Value::String(value.to_string()));
    }
    if let Ok(value) = row.try_get::<Option<laravel::numeric::Decimal>>(name) {
        return value.map_or(Value::Null, |value| Value::String(value.to_string()));
    }
    row.try_get::<Option<Value>>(name).ok().flatten().unwrap_or(Value::Null)
}

/// Turn databases that store booleans as integers (SQLite, MySQL) into JSON booleans.
pub(crate) fn coerce_booleans<'a>(record: &mut Record, columns: impl IntoIterator<Item = &'a str>) {
    for column in columns {
        if let Some(value) = record.0.get_mut(column)
            && let Some(number) = value.as_i64()
        {
            *value = Value::Bool(number != 0);
        }
    }
}

/// The database value for a primary key given in a URL or JSON: an integer when it looks like
/// one, text otherwise.
pub(crate) fn key_value(value: &Value) -> Option<DbValue<'static>> {
    match value {
        Value::Number(number) => number.as_i64().map(|id| DbValue::BigInteger(Some(id))),
        Value::String(text) => Some(match text.parse::<i64>() {
            Ok(id) => DbValue::BigInteger(Some(id)),
            Err(_) => DbValue::Text(Some(Cow::Owned(text.clone()))),
        }),
        _ => None,
    }
}

pub(crate) fn key_from_str(text: &str) -> DbValue<'static> {
    key_value(&Value::String(text.to_owned())).unwrap_or(DbValue::Text(None))
}

/// The values to write for a submitted form, cast by each field's kind. Passwords are hashed, and
/// a blank password on edit keeps the stored one.
pub(crate) async fn values(
    fields: impl Iterator<Item = &Field>,
    input: &Map<String, Value>,
    editing: bool,
) -> laravel::Result<Values> {
    // A many-to-many select's choices live in its pivot table, and a has one layout's fields in
    // the related row.
    cast_values(
        fields.filter(|field| field.pivot.is_none() && field.has_one.is_none()),
        input,
        editing,
    )
    .await
}

/// [`values`] for exactly `fields`, wherever their values are written.
pub(crate) async fn cast_values(
    fields: impl Iterator<Item = &Field>,
    input: &Map<String, Value>,
    editing: bool,
) -> laravel::Result<Values> {
    let mut values = Values::new();
    for field in fields.filter(|field| field.dehydrated) {
        // A field left out of the request keeps its stored value on edit, and gets its default on create.
        let submitted = match input.get(field.name()) {
            Some(value) => value.clone(),
            None if editing => continue,
            None => field.default.clone().unwrap_or(Value::Null),
        };
        let submitted = field.clean(submitted);
        // A morph-to select's value fills two columns: the table, and the row's key.
        if field.kind() == FieldKind::MorphToSelect {
            let (kind, id) = match &submitted {
                Value::Object(morph) => (
                    morph.get("type").and_then(text),
                    morph.get("id").map_or(DbValue::BigInteger(None), number),
                ),
                _ => (None, DbValue::BigInteger(None)),
            };
            values = values
                .set(format!("{}_type", field.name()), DbValue::Text(kind.map(Cow::Owned)))
                .set(format!("{}_id", field.name()), id);
            continue;
        }
        let value = match field.kind() {
            FieldKind::Number | FieldKind::Slider => number(&submitted),
            FieldKind::Select if field.has_numeric_options() && !field.is_json() => number(&submitted),
            FieldKind::Toggle | FieldKind::Checkbox => DbValue::Boolean(Some(truthy(&submitted))),
            _ if field.is_json() => match submitted {
                Value::Null => DbValue::Text(None),
                value => DbValue::Text(Some(Cow::Owned(value.to_string()))),
            },
            FieldKind::Password => match text(&submitted) {
                Some(password) => {
                    let hash = laravel::hash::make(&password).await?;
                    DbValue::Text(Some(Cow::Owned(hash.as_ref().to_owned())))
                }
                None if editing => continue,
                None => DbValue::Text(None),
            },
            // A custom component's value keeps its JSON type: numbers stay numbers.
            FieldKind::Custom => match &submitted {
                Value::String(text) if text.is_empty() => DbValue::Text(None),
                value => cast(value),
            },
            _ => DbValue::Text(text(&submitted).map(Cow::Owned)),
        };
        values = values.set(field.name(), value);
    }
    Ok(values)
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) if text.is_empty() => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

fn number(value: &Value) -> DbValue<'static> {
    let parsed = match value {
        Value::Number(number) => Some(number.clone()),
        Value::String(text) => text
            .trim()
            .parse::<i64>()
            .map(Number::from)
            .ok()
            .or_else(|| text.trim().parse::<f64>().ok().and_then(Number::from_f64)),
        _ => None,
    };
    match parsed {
        Some(number) if number.is_i64() => DbValue::BigInteger(number.as_i64()),
        Some(number) => DbValue::Double(number.as_f64()),
        None => DbValue::Double(None),
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_i64().is_some_and(|number| number != 0),
        Value::String(text) => matches!(text.as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

pub(crate) fn now() -> DbValue<'static> {
    DbValue::Timestamp(Some(laravel::now().timestamp()))
}

/// A query on `name`, with only the current tenant's rows when the table belongs to tenants.
pub(crate) fn table(name: &str) -> db::Builder {
    let builder = db::table(name.to_owned());
    let builder = match crate::tenancy::current() {
        Some(tenant) if tenant.scopes(name) => {
            let (column, key) = tenant.ownership();
            builder.filter(db::col(format!("{name}.{column}")).eq(key))
        }
        _ => builder,
    };
    crate::structure::scope(builder, name)
}

/// Parse JSON stored as text back into lists and objects, for fields that hold JSON.
pub(crate) fn decode_json<'a>(record: &mut Record, columns: impl IntoIterator<Item = &'a str>) {
    for column in columns {
        if let Some(value) = record.0.get_mut(column)
            && let Value::String(text) = value
            && let Ok(parsed) = serde_json::from_str::<Value>(text)
        {
            *value = parsed;
        }
    }
}

/// Add the keys a lifecycle hook put in `input`: those neither submitted nor a form field.
pub(crate) fn extra_values(
    mut values: Values,
    input: &Map<String, Value>,
    form: &crate::forms::Form,
    submitted: &[String],
) -> Values {
    let fields: Vec<&str> = form.fields().iter().map(|field| field.name()).collect();
    for (key, value) in input {
        if !fields.contains(&key.as_str()) && !submitted.contains(key) {
            values = values.set(key, cast(value));
        }
    }
    values
}

/// A JSON value as a database value: lists and objects become JSON text.
pub(crate) fn cast(value: &Value) -> DbValue<'static> {
    match value {
        Value::Null => DbValue::Text(None),
        Value::Bool(flag) => DbValue::Boolean(Some(*flag)),
        Value::Number(number) => match number.as_i64() {
            Some(integer) => DbValue::BigInteger(Some(integer)),
            None => DbValue::Double(number.as_f64()),
        },
        Value::String(text) => DbValue::Text(Some(Cow::Owned(text.clone()))),
        other => DbValue::Text(Some(Cow::Owned(other.to_string()))),
    }
}
