//! Checking a [`Wizard`](crate::forms::Wizard)'s steps before the next one shows.
//!
//! Before moving on, the browser sends the form as it would to save it, with `_step` set to the
//! step it is leaving. The handler then validates only the fields of the steps up to that one
//! and answers `204 No Content`, or with the usual validation errors, instead of saving.

use laravel::http::{IntoResponse, Response, StatusCode};
use serde_json::{Map, Value};

use crate::forms::Form;

/// Take `_step` out of a submitted form. Without one, `None`: go on and save. With one, the
/// answer to send: `204` when the steps up to it are valid, a 404 when the form has no wizard
/// step by that name, or validation errors keyed as on save.
pub(crate) async fn check_step(
    form: &Form,
    input: &mut Map<String, Value>,
    table: &str,
    editing: Option<&Value>,
) -> laravel::Result<Option<Response>> {
    let Some(step) = input.remove("_step") else {
        return Ok(None);
    };
    let step = step.as_str().unwrap_or_default();
    let Some(steps) = form.up_to_step(step, editing.is_some(), input) else {
        return Err(laravel::abort(404));
    };
    steps.validate(input, table, editing).await?;
    Ok(Some(StatusCode::NO_CONTENT.into_response()))
}
