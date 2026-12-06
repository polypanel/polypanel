//! Route parameters, read the way Laravel's `Params` reads them, without the `{tenant}` parameter
//! of a [tenant](crate::tenancy) panel's routes. Under a [nested resource](crate::Resource::parent)'s
//! path, the parent record is left out and the resource's slug comes first, as in any resource's.

use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use laravel::routing::CurrentRoute;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::structure::PARENT;

/// The parameter that holds the tenant in a tenant panel's URLs.
pub(crate) const TENANT: &str = "tenant";

/// A handler argument: the route's parameters other than `{tenant}`, as one value or a tuple in
/// their order. A value that doesn't parse answers `404`.
pub struct Params<T>(pub T);

impl<T: DeserializeOwned + Send, S: Send + Sync> FromRequestParts<S> for Params<T> {
    type Rejection = laravel::Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let all: Vec<(String, String)> = match parts.extensions.get::<CurrentRoute>() {
            Some(route) => route.params().to_vec(),
            None => {
                let laravel::routing::Params(all) =
                    laravel::routing::Params::<Vec<(String, String)>>::from_request_parts(parts, state).await?;
                all
            }
        };
        let mut values: Vec<String> = Vec::with_capacity(all.len());
        // A nested resource's path names its parent record, then the resource itself.
        if all.iter().any(|(name, _)| name == PARENT)
            && let Some(nesting) = crate::structure::nesting()
        {
            values.push(nesting.child);
        }
        values.extend(
            all.into_iter()
                .filter(|(name, _)| name != TENANT && name != PARENT)
                .map(|(_, value)| value),
        );
        parse(&values).map(Params).ok_or_else(|| laravel::abort(404))
    }
}

/// `values` as `T`: one value, or a tuple. Each value is read as a string, else as JSON, so
/// `"7"` fits a `String` or an `i64`.
fn parse<T: DeserializeOwned>(values: &[String]) -> Option<T> {
    let one = |value: &str| -> Vec<Value> {
        let mut options = vec![Value::String(value.to_owned())];
        if let Ok(parsed) = serde_json::from_str::<Value>(value)
            && !parsed.is_string()
        {
            options.push(parsed);
        }
        options
    };
    match values {
        [value] => one(value)
            .into_iter()
            .find_map(|candidate| serde_json::from_value(candidate).ok()),
        _ => {
            // Strings first; tuples of numbers are read as JSON.
            let strings = Value::Array(values.iter().cloned().map(Value::String).collect());
            serde_json::from_value(strings).ok().or_else(|| {
                let parsed = values
                    .iter()
                    .map(|value| serde_json::from_str(value).unwrap_or_else(|_| Value::String(value.clone())))
                    .collect();
                serde_json::from_value(Value::Array(parsed)).ok()
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_parse_as_one_value_or_a_tuple() {
        assert_eq!(parse::<String>(&["products".into()]), Some("products".to_owned()));
        assert_eq!(parse::<i64>(&["7".into()]), Some(7));
        assert_eq!(parse::<usize>(&["x".into()]), None);
        assert_eq!(
            parse::<(String, String)>(&["products".into(), "7".into()]),
            Some(("products".to_owned(), "7".to_owned()))
        );
    }
}
