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
use crate::panel::CurrentPanel;
use crate::params::Params;

/// The session key holding the paths this session uploaded, as `disk:path`.
const UPLOADS: &str = "polypanel.uploads";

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
    panel: CurrentPanel,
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
    // `name` is a field's name, or its path into repeaters and blocks, as `variants.image`.
    let field = form
        .field_at(editing, name)
        .filter(|field| field.kind() == FieldKind::FileUpload)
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
/// `POST /{panel}/{resource}/actions/{scope}/{action}/upload`: store a file for one of an action
/// form's upload fields. `record` names the record a record action runs on.
pub async fn upload_for_action(
    panel: CurrentPanel,
    Params((slug, scope, name)): Params<(String, String, String)>,
    input: ValidRequest<UploadInput>,
) -> laravel::Result<Json<Value>> {
    let resource = handlers::find(&panel, &slug)?;
    let request = input.request();
    let viewer = panel.viewer(request).await?;
    let record = input.record.clone().map(Value::String);
    let (action, _, _) = handlers::find_action(resource.as_ref(), &viewer, &scope, &name, record.as_ref()).await?;
    let form = action.form_schema();
    Ok(Json(store(&form, false, &input.field, &input.file, request).await?))
}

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

/// Fail unless every path the upload fields submit, inside repeater items and builder blocks
/// too, was uploaded in this session or is already the record's (`current`). Run it after hidden
/// fields are cleared.
pub(crate) fn check(
    form: &Form,
    _editing: bool,
    data: &Map<String, Value>,
    current: Option<&Map<String, Value>>,
    request: &Request,
) -> laravel::Result<()> {
    let issued: Vec<String> = request
        .session()
        .ok()
        .and_then(|session| session.get(UPLOADS))
        .unwrap_or_default();
    let kept: Vec<String> = current
        .map(|record| files(form.components(), record).iter().map(FileRef::id).collect())
        .unwrap_or_default();
    let mut errors = InvalidInput::new();
    let mut refused: Vec<String> = Vec::new();
    for file in files(form.components(), data) {
        let id = file.id();
        if !kept.contains(&id) && !issued.contains(&id) && !refused.contains(&file.key) {
            errors.add(file.key.clone(), format!("The {} upload is invalid.", file.label));
            refused.push(file.key);
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

/// Delete the files `before` held that `after` no longer does, for the form's upload fields,
/// inside repeater items and builder blocks too.
pub(crate) async fn clean_up(form: &Form, before: &Map<String, Value>, after: &Map<String, Value>) {
    let kept: Vec<String> = files(form.components(), after).iter().map(FileRef::id).collect();
    for file in files(form.components(), before) {
        if kept.contains(&file.id()) {
            continue;
        }
        if let Ok(disk) = laravel::storage::disk(&file.disk) {
            // A file that's already gone needs no deleting.
            let _ = disk.delete(&file.path).await;
        }
    }
}

/// One file an upload field holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileRef {
    pub(crate) disk: String,
    pub(crate) path: String,
    /// Where the value is in the form's values, as `image` or `variants.0.image`.
    pub(crate) key: String,
    label: String,
}

impl FileRef {
    fn id(&self) -> String {
        format!("{}:{}", self.disk, self.path)
    }
}

/// Every file the upload fields among `fields` hold in `values`, inside repeater items and
/// builder blocks too, whether their lists arrive as JSON or as JSON text.
pub(crate) fn files(fields: &[Field], values: &Map<String, Value>) -> Vec<FileRef> {
    let mut found = Vec::new();
    collect_files(fields, values, "", &mut found);
    found
}

fn collect_files(fields: &[Field], values: &Map<String, Value>, prefix: &str, found: &mut Vec<FileRef>) {
    for field in leaves(fields) {
        let key = format!("{prefix}{}", field.name());
        match field.kind() {
            FieldKind::FileUpload => {
                let disk = field.upload_disk().unwrap_or("public").to_owned();
                for path in paths(values.get(field.name())) {
                    found.push(FileRef {
                        disk: disk.clone(),
                        path,
                        key: key.clone(),
                        label: field.resolved_label(),
                    });
                }
            }
            FieldKind::Repeater => {
                for (index, item) in items(values.get(field.name())).iter().enumerate() {
                    if let Value::Object(item) = item {
                        collect_files(&field.children, item, &format!("{key}.{index}."), found);
                    }
                }
            }
            FieldKind::Builder => {
                for (index, item) in items(values.get(field.name())).iter().enumerate() {
                    if let Some((children, Value::Object(data))) = block_of(field, item) {
                        collect_files(children, data, &format!("{key}.{index}.data."), found);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Replace each file path in `values` with what `renamed` gives it, dropping paths it maps to
/// `None` and keeping those it doesn't know, through repeater items and builder blocks. Lists keep
/// their shape: JSON stays JSON, and JSON text stays text.
pub(crate) fn rename_files(
    fields: &[Field],
    values: &mut Map<String, Value>,
    renamed: &std::collections::HashMap<String, Option<String>>,
) {
    for field in leaves(fields) {
        let Some(value) = values.get_mut(field.name()) else {
            continue;
        };
        match field.kind() {
            FieldKind::FileUpload => {
                let rename = |path: &str| renamed.get(path).cloned().unwrap_or_else(|| Some(path.to_owned()));
                let list = || {
                    paths(Some(value))
                        .iter()
                        .filter_map(|path| rename(path))
                        .collect::<Vec<_>>()
                };
                let next = match &*value {
                    Value::String(text) if text.trim_start().starts_with('[') => {
                        Value::String(serde_json::to_string(&list()).unwrap_or_default())
                    }
                    Value::String(text) if !text.is_empty() => rename(text).map_or(Value::Null, Value::String),
                    Value::Array(_) => Value::from(list()),
                    other => other.clone(),
                };
                *value = next;
            }
            FieldKind::Repeater | FieldKind::Builder => {
                let text = value.is_string();
                let mut list = items(Some(value));
                for item in &mut list {
                    if field.kind() == FieldKind::Repeater {
                        if let Value::Object(item) = item {
                            rename_files(&field.children, item, renamed);
                        }
                    } else if let Some(children) = block_of(field, item).map(|(children, _)| children.to_vec())
                        && let Some(Value::Object(data)) = item.get_mut("data")
                    {
                        rename_files(&children, data, renamed);
                    }
                }
                *value = if text {
                    Value::String(Value::Array(list).to_string())
                } else {
                    Value::Array(list)
                };
            }
            _ => {}
        }
    }
}

/// The fields holding values among `fields`, through layouts.
fn leaves(fields: &[Field]) -> Vec<&Field> {
    let mut found = Vec::new();
    for field in fields {
        field.collect_leaves(false, None, &mut found);
    }
    found
}

/// A repeater's or builder's items, from a list or a list stored as JSON text.
fn items(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::String(text)) => match serde_json::from_str(text) {
            Ok(Value::Array(items)) => items,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// A builder item's block fields and data.
fn block_of<'a>(builder: &'a Field, item: &'a Value) -> Option<(&'a [Field], &'a Value)> {
    let kind = item.get("type")?.as_str()?;
    let block = builder.blocks.iter().find(|block| block.name == kind)?;
    Some((&block.children, item.get("data")?))
}

/// Add `_files` to a form's `values`: the URL of each file its upload fields hold, inside
/// repeater items and builder blocks too.
pub(crate) async fn attach_form_urls(form: &Form, values: &mut Map<String, Value>) {
    let mut found = Map::new();
    for file in files(form.components(), values) {
        if found.contains_key(&file.path) {
            continue;
        }
        let Ok(disk) = laravel::storage::disk(&file.disk) else {
            continue;
        };
        if let Some(url) = url(&disk, &file.path).await {
            found.insert(file.path, Value::String(url));
        }
    }
    if !found.is_empty() {
        values.insert("_files".to_owned(), Value::Object(found));
    }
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

    #[test]
    fn files_are_found_and_renamed_inside_repeaters_and_blocks() {
        use crate::forms::{Block, Builder, FileUpload, Repeater};

        let form = Form::make().schema([
            FileUpload::make("image"),
            Repeater::make("variants").schema([FileUpload::make("photo").disk("local")]),
            Builder::make("content").blocks([Block::make("gallery").schema([FileUpload::make("images").multiple()])]),
        ]);
        // As the database holds them: lists as JSON text.
        let stored = json!({
            "image": "a.png",
            "variants": r#"[{"photo":"v1.png"},{"photo":null}]"#,
            "content": r#"[{"type":"gallery","data":{"images":["g1.png","g2.png"]}}]"#,
        });
        let mut stored = stored.as_object().unwrap().clone();
        let found: Vec<(String, String, String)> = files(form.components(), &stored)
            .into_iter()
            .map(|file| (file.disk, file.path, file.key))
            .collect();
        assert_eq!(
            found,
            [
                ("public".into(), "a.png".into(), "image".into()),
                ("local".into(), "v1.png".into(), "variants.0.photo".into()),
                ("public".into(), "g1.png".into(), "content.0.data.images".into()),
                ("public".into(), "g2.png".into(), "content.0.data.images".into()),
            ]
        );

        let renamed = std::collections::HashMap::from([
            ("v1.png".to_owned(), Some("v1-copy.png".to_owned())),
            ("g2.png".to_owned(), None),
        ]);
        rename_files(form.components(), &mut stored, &renamed);
        assert_eq!(stored["image"], "a.png");
        let variants: Value = serde_json::from_str(stored["variants"].as_str().unwrap()).unwrap();
        assert_eq!(variants[0]["photo"], "v1-copy.png");
        let content: Value = serde_json::from_str(stored["content"].as_str().unwrap()).unwrap();
        assert_eq!(content[0]["data"]["images"], json!(["g1.png"]));
    }
}
