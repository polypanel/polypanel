//! Visual Module Builder API & Studio handlers for PolyPanel (Stage M3).
//!
//! 100% protocol parity with PHP `BuilderController`:
//! `Draft` -> `Live Sandbox Preview` -> `Publish` -> `Rollback` to any stored `schema_version`,
//! with mandatory server-side [`SchemaLinter`](crate::engine::SchemaLinter) enforcement.

use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::dynamic::{DynamicModuleResolver, SchemaValidatorNormalizer};
use crate::engine::{PutStatus, SchemaRecord};
use crate::logic::DeclarativeLogic;
use crate::panel::{CurrentPanel, Panel};
use crate::params::Params;

fn ensure_builder(panel: &Panel) -> laravel::Result<()> {
    if !panel.has_builder() {
        return Err(laravel::abort(404));
    }
    Ok(())
}

async fn serialize_summary(panel: &Panel, record: &SchemaRecord) -> laravel::Result<Value> {
    let slug = DynamicModuleResolver::slug_for(record);
    let res = record.schema.get("resource").and_then(Value::as_object);
    let label = res
        .and_then(|r| r.get("label"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(&record.key);
    let plural = res
        .and_then(|r| r.get("pluralLabel"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(&record.key);
    let versions_count = panel.schema_engine().versions(&record.key).await?.len();

    Ok(json!({
        "key": record.key,
        "slug": slug,
        "label": label,
        "pluralLabel": plural,
        "version": record.version,
        "hash": record.hash,
        "source": record.source,
        "status": record.status,
        "liveUrl": if record.status == "published" { Value::String(panel.url(&[&slug])) } else { Value::Null },
        "versionsCount": versions_count,
    }))
}

fn is_valid_schema_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

pub async fn index(panel: CurrentPanel, request: Request) -> laravel::Result<Response> {
    ensure_builder(&panel)?;
    let viewer = panel.viewer(&request).await?;
    let engine = panel.schema_engine();
    let stored = engine.all(None).await?;

    let mut modules = Vec::with_capacity(stored.len());
    for rec in &stored {
        modules.push(serialize_summary(&panel, rec).await?);
    }

    let relation_tables: Vec<Value> = panel
        .resources()
        .iter()
        .map(|r| {
            json!({
                "table": r.model_table(),
                "label": r.plural_model_label(),
                "primaryKey": r.primary_key(),
            })
        })
        .collect();

    Ok(inertia::render(
        "PolyPanel/ModuleBuilder",
        props! {
            panel => panel.shell(Some("__builder"), &viewer).await?,
            builderUrl => panel.url(&["builder"]),
            modules,
            relationTables => relation_tables,
        },
    )
    .into_response())
}

pub async fn show(
    panel: CurrentPanel,
    Params(schema_key): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    ensure_builder(&panel)?;
    let _viewer = panel.viewer(&request).await?;
    let engine = panel.schema_engine();
    let latest = engine.get(&schema_key, None).await?.or_abort(404)?;
    let versions: Vec<Value> = engine
        .versions(&schema_key)
        .await?
        .into_iter()
        .map(|v| {
            json!({
                "version": v.version,
                "hash": v.hash,
                "source": v.source,
                "status": v.status,
            })
        })
        .collect();

    Ok(Json(json!({
        "module": serialize_summary(&panel, &latest).await?,
        "schema": latest.schema,
        "versions": versions,
    }))
    .into_response())
}

pub async fn store(panel: CurrentPanel, request: Request) -> laravel::Result<Response> {
    ensure_builder(&panel)?;
    let _viewer = panel.viewer(&request).await?;
    let body: Map<String, Value> = request.parse()?;

    let key = body
        .get("schema_key")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    let status = match body.get("status").and_then(Value::as_str) {
        Some("published") => "published",
        _ => "draft",
    };

    if !is_valid_schema_key(&key) {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "message": "schema_key must contain only letters, digits, dots, underscores, or hyphens.",
                "errors": { "schema_key": ["Invalid schema_key format."] }
            })),
        )
            .into_response());
    }

    let Some(mut schema) = body.get("schema").cloned().filter(Value::is_object) else {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "message": "schema must be a JSON object.",
                "errors": { "schema": ["schema must be a JSON object."] }
            })),
        )
            .into_response());
    };

    if let Some(obj) = schema.as_object_mut() {
        obj.insert("schema_key".to_owned(), Value::String(key.clone()));
    }

    let engine = panel.schema_engine();
    let outcome = match engine.register_schema(&key, schema, "builder", status).await {
        Ok(outcome) => outcome,
        Err(err) => {
            return Ok((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "message": err.to_string(),
                    "errors": { "schema": [err.to_string()] }
                })),
            )
                .into_response());
        }
    };

    let code = if outcome.status == PutStatus::Created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    let status_str = match outcome.status {
        PutStatus::Created => "created",
        PutStatus::Updated => "updated",
        PutStatus::Unchanged => "unchanged",
        PutStatus::Skipped => "skipped",
    };

    Ok((
        code,
        Json(json!({
            "status": status_str,
            "module": serialize_summary(&panel, &outcome.record).await?,
            "schema": outcome.record.schema,
        })),
    )
        .into_response())
}

pub async fn publish(
    panel: CurrentPanel,
    Params(schema_key): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    ensure_builder(&panel)?;
    let _viewer = panel.viewer(&request).await?;
    let body: Map<String, Value> = request.parse().unwrap_or_default();
    let version = body.get("version").and_then(Value::as_u64).map(|v| v as u32);

    let engine = panel.schema_engine();
    let outcome = match engine.publish(&schema_key, version).await {
        Ok(Some(outcome)) => outcome,
        Ok(None) => return Err(laravel::abort(404)),
        Err(err) => {
            return Ok((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "message": err.to_string(),
                    "errors": { "schema": [err.to_string()] }
                })),
            )
                .into_response());
        }
    };

    Ok(Json(json!({
        "status": "published",
        "module": serialize_summary(&panel, &outcome.record).await?,
        "schema": outcome.record.schema,
    }))
    .into_response())
}

pub async fn rollback(
    panel: CurrentPanel,
    Params(schema_key): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    ensure_builder(&panel)?;
    let _viewer = panel.viewer(&request).await?;
    let body: Map<String, Value> = request.parse().unwrap_or_default();
    let target_version = body.get("version").and_then(Value::as_u64).unwrap_or(0) as u32;
    if target_version < 1 {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "message": "version must be a positive integer." })),
        )
            .into_response());
    }

    let engine = panel.schema_engine();
    let outcome = match engine.rollback(&schema_key, target_version).await {
        Ok(Some(outcome)) => outcome,
        Ok(None) => return Err(laravel::abort(404)),
        Err(err) => {
            return Ok((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "message": err.to_string(),
                    "errors": { "schema": [err.to_string()] }
                })),
            )
                .into_response());
        }
    };

    Ok(Json(json!({
        "status": "updated",
        "module": serialize_summary(&panel, &outcome.record).await?,
        "schema": outcome.record.schema,
    }))
    .into_response())
}

pub async fn preview(
    panel: CurrentPanel,
    Params(schema_key): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    ensure_builder(&panel)?;
    let _viewer = panel.viewer(&request).await?;
    let body: Map<String, Value> = request.parse().unwrap_or_default();
    let sample_payload = body
        .get("payload")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let record = if let Some(schema) = body.get("schema").filter(|v| v.is_object()) {
        SchemaRecord {
            key: schema_key.clone(),
            version: 0,
            hash: String::new(),
            source: "builder".to_owned(),
            status: "draft".to_owned(),
            schema: schema.clone(),
        }
    } else {
        panel.schema_engine().get(&schema_key, None).await?.or_abort(404)?
    };

    let normalized = match SchemaValidatorNormalizer::validate_and_normalize(&record, &sample_payload, false, None) {
        Ok(map) => map,
        Err(err) => {
            return Ok((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "valid": false,
                    "message": err.to_string(),
                })),
            )
                .into_response());
        }
    };

    let mut computed = normalized.clone();
    DeclarativeLogic::apply_computed_fields(&record.schema, &mut computed);

    Ok(Json(json!({
        "valid": true,
        "normalized": normalized,
        "computed": computed,
        "workflowActions": DeclarativeLogic::workflow_action_schemas(&record.schema),
        "hiddenWorkflowActions": DeclarativeLogic::hidden_workflow_actions(&record.schema, &computed),
    }))
    .into_response())
}

pub async fn destroy(
    panel: CurrentPanel,
    Params(schema_key): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    ensure_builder(&panel)?;
    let _viewer = panel.viewer(&request).await?;
    let engine = panel.schema_engine();
    engine.get(&schema_key, None).await?.or_abort(404)?;
    let before = engine.versions(&schema_key).await?.len();
    engine.forget(&schema_key).await?;
    if engine.versions(&schema_key).await?.len() == before {
        // Shared by every tenant, so one of them can't delete it.
        return Err(laravel::abort(409));
    }

    Ok(Json(json!({ "deleted": true, "schema_key": schema_key })).into_response())
}
