//! File uploads for [`FileUpload`](crate::forms::FileUpload) fields.
//!
//! The browser uploads each file as soon as it's chosen, to `POST /{panel}/{resource}/upload`,
//! which checks the file against the field, stores it on the field's disk, and remembers its path
//! in the session. The form then submits paths. Saving takes a path only when this session
//! uploaded it or the record already had it, and deletes the files the record no longer holds.

use std::time::Duration;

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest, Validate};
use serde_json::{Map, Value, json};

use crate::forms::{Field, FieldKind, Form};
use crate::handlers;
use crate::panel::Panel;

/// The session key holding the paths this session uploaded, as `disk:path`.
const UPLOADS: &str = "tram.uploads";

/// How many uploads the session remembers; the oldest are forgotten first.
const REMEMBERED: usize = 200;

/// The multipart body of an upload: the field's name, the file, and the record being edited.
#[derive(serde::Deserialize, Validate)]
#[validate(anyone)]
pub struct UploadInput {
    #[validate(required)]
    pub(crate) field: String,
    #[validate(required)]
    pub(crate) file: UploadedFile,
    #[serde(default)]
    pub(crate) record: Option<String>,
}

/// `POST /{panel}/{resource}/upload`: store a file for one of the resource form's upload fields.
pub async fn upload(
    panel: Inject<Panel>,
    Params(slug): Params<String>,
    input: ValidRequest<UploadInput>,
) -> laravel::Result<Json<Value>> {
    let resource = handlers::find(&panel, &slug)?;
    let request = input.request();
    let viewer = panel.viewer(request).await?;
    let editing = match &input.record {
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
    Ok(Json(store(&form, editing, &input.field, &input.file, request).await?))
}

/// Check `file` against the form's upload field `name`, store it, and remember its path.
pub(crate) async fn store(
    form: &Form,
    editing: bool,
    name: &str,
    file: &UploadedFile,
    request: &Request,
) -> laravel::Result<Value> {
    let field = form
        .visible(editing)
        .find(|field| field.name() == name && field.kind() == FieldKind::FileUpload)
        .or_abort(404)?;
    let spec = field.upload.as_ref().or_abort(404)?;
    let label = field.resolved_label();

    if let Some(max) = spec.max_size
        && file.size() > max.saturating_mul(1024)
    {
        return Err(invalid(format!("The {label} may not be greater than {max} kilobytes.")));
    }
    if !spec.accept.is_empty() && !accepts(&spec.accept, file) {
        return Err(invalid(format!(
            "The {label} must be a file of type: {}.",
            spec.accept.join(", ")
        )));
    }

    let path = file.store(spec.directory.clone()).disk(spec.disk.clone()).await?;
    if let Ok(session) = request.session() {
        let mut issued: Vec<String> = session.get(UPLOADS).unwrap_or_default();
        issued.push(format!("{}:{path}", spec.disk));
        let excess = issued.len().saturating_sub(REMEMBERED);
        issued.drain(..excess);
        session.put(UPLOADS, issued);
    }
    let disk = laravel::storage::disk(&spec.disk)?;
    Ok(json!({
        "path": path,
        "url": url(&disk, &path).await,
        "name": file.client_name(),
        "size": file.size(),
    }))
}

fn invalid(message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("file", message);
    errors.into()
}

/// Whether the file matches one of `accept`: a content type, a group such as `image/*`, or an
/// extension such as `.pdf`.
fn accepts(accept: &[String], file: &UploadedFile) -> bool {
    let content_type = file
        .content_type()
        .or_else(|| file.client_content_type())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let extension = file
        .extension()
        .or_else(|| file.client_extension())
        .unwrap_or_default()
        .to_ascii_lowercase();
    accept.iter().any(|pattern| {
        let pattern = pattern.trim().to_ascii_lowercase();
        if let Some(wanted) = pattern.strip_prefix('.') {
            wanted == extension
        } else if let Some(group) = pattern.strip_suffix("/*") {
            content_type.split('/').next() == Some(group)
        } else {
            pattern == content_type
        }
    })
}

/// The paths a file value holds: one path, a list of paths, or that list as JSON text.
pub(crate) fn paths(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(text)) if text.trim_start().starts_with('[') => {
            paths(serde_json::from_str::<Value>(text).ok().as_ref())
        }
        Some(Value::String(text)) if !text.is_empty() => vec![text.clone()],
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

/// Fail unless every path the active upload fields submit was uploaded in this session or is
/// already the record's (`current`).
pub(crate) fn check(
    form: &Form,
    editing: bool,
    data: &Map<String, Value>,
    current: Option<&Map<String, Value>>,
    request: &Request,
) -> laravel::Result<()> {
    let issued: Vec<String> = request
        .session()
        .ok()
        .and_then(|session| session.get(UPLOADS))
        .unwrap_or_default();
    let mut errors = InvalidInput::new();
    for field in upload_fields(form.active(editing, data)) {
        let disk = field.upload_disk().unwrap_or_default();
        let kept = current
            .map(|record| paths(record.get(field.name())))
            .unwrap_or_default();
        let foreign = paths(data.get(field.name()))
            .iter()
            .any(|path| !kept.contains(path) && !issued.contains(&format!("{disk}:{path}")));
        if foreign {
            errors.add(
                field.name(),
                format!("The {} upload is invalid.", field.resolved_label()),
            );
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

/// Delete the files `before` held that `after` no longer does, for the form's upload fields.
pub(crate) async fn clean_up(form: &Form, before: &Map<String, Value>, after: &Map<String, Value>) {
    for field in upload_fields(form.fields().into_iter()) {
        let kept = paths(after.get(field.name()));
        let Some(Ok(disk)) = field.upload_disk().map(laravel::storage::disk) else {
            continue;
        };
        for path in paths(before.get(field.name())) {
            if !kept.contains(&path) {
                // A file that's already gone needs no deleting.
                let _ = disk.delete(&path).await;
            }
        }
    }
}

fn upload_fields<'a>(fields: impl Iterator<Item = &'a Field>) -> impl Iterator<Item = &'a Field> {
    fields.filter(|field| field.kind() == FieldKind::FileUpload)
}

/// The form's upload fields as (name, disk) pairs, for [`urls`].
pub(crate) fn form_files(form: &Form) -> Vec<(String, String)> {
    upload_fields(form.fields().into_iter())
        .filter_map(|field| Some((field.name().to_owned(), field.upload_disk()?.to_owned())))
        .collect()
}

/// The URL of each file `record` holds in the `files` columns, keyed by path: a public URL, or a
/// signed one that lasts an hour on a private disk.
pub(crate) async fn urls(files: &[(String, String)], record: &Map<String, Value>) -> Map<String, Value> {
    let mut found = Map::new();
    for (name, disk) in files {
        let Ok(disk) = laravel::storage::disk(disk) else {
            continue;
        };
        for path in paths(record.get(name)) {
            if let Some(url) = url(&disk, &path).await {
                found.insert(path, Value::String(url));
            }
        }
    }
    found
}

/// Add `_files`, the URL of each file the record holds, when it holds any.
pub(crate) async fn attach_urls(files: &[(String, String)], record: &mut Map<String, Value>) {
    if files.is_empty() {
        return;
    }
    let found = urls(files, record).await;
    if !found.is_empty() {
        record.insert("_files".to_owned(), Value::Object(found));
    }
}

async fn url(disk: &laravel::storage::Disk, path: &str) -> Option<String> {
    match disk.url(path).await {
        Ok(url) => Some(url),
        Err(_) => disk.temporary_url(path, Duration::from_secs(3600)).await.ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_values_hold_one_path_or_a_list() {
        assert_eq!(paths(Some(&json!("a/b.png"))), vec!["a/b.png"]);
        assert_eq!(paths(Some(&json!(["a.pdf", "", "b.pdf"]))), vec!["a.pdf", "b.pdf"]);
        assert_eq!(paths(Some(&json!(r#"["a.pdf"]"#))), vec!["a.pdf"]);
        assert!(paths(Some(&json!(""))).is_empty());
        assert!(paths(Some(&Value::Null)).is_empty());
        assert!(paths(None).is_empty());
    }
}
