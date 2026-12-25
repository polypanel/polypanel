//! Integration tests for the Rust Dynamic Data Engine (`DynamicRecordStore::paginate`,
//! transactional index writes, and hybrid `Panel::dynamic_modules(true)` HTTP routing).

use std::collections::HashMap;
use std::sync::Arc;

use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::prelude::*;
use serde_json::{Map, Value};

async fn staff() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

fn supplier_schema(slug: &str) -> Value {
    json!({
        "panel": "admin",
        "resource": {
            "slug": slug,
            "label": "Supplier Evaluation",
            "pluralLabel": "Supplier Evaluations",
            "navigationIcon": "clipboard-document-check",
            "navigationGroup": "Operations",
            "recordTitleAttribute": "supplier_name",
            "softDeletes": true
        },
        "form": {
            "columns": 2,
            "fields": [
                { "name": "supplier_name", "kind": "text", "label": "Supplier Name", "required": true, "indexed": true },
                { "name": "quality_score", "kind": "number", "label": "Quality Score", "required": true, "min": 0, "max": 100, "indexed": true },
                {
                    "name": "status",
                    "kind": "select",
                    "label": "Status",
                    "required": true,
                    "default": "pending",
                    "options": [
                        { "value": "pending", "label": "Pending" },
                        { "value": "approved", "label": "Approved" },
                        { "value": "rejected", "label": "Rejected" }
                    ]
                },
                { "name": "is_preferred", "kind": "toggle", "label": "Preferred", "indexed": true },
                {
                    "name": "rejection_reason",
                    "kind": "textarea",
                    "label": "Rejection Reason",
                    "required": true,
                    "visibleWhen": { "field": "status", "values": ["rejected"], "filled": false, "negate": false }
                }
            ]
        },
        "table": {
            "columns": [
                { "name": "supplier_name", "label": "Supplier", "searchable": true, "sortable": true, "format": { "type": "text" } },
                { "name": "quality_score", "label": "Score", "searchable": false, "sortable": true, "format": { "type": "number" } },
                { "name": "status", "label": "Status", "searchable": false, "sortable": false, "format": { "type": "badge" } }
            ],
            "filters": [
                { "name": "status", "column": "status", "type": "select" },
                { "name": "is_preferred", "column": "is_preferred", "type": "ternary" }
            ]
        }
    })
}

fn db_engine() -> Arc<SchemaEngine> {
    Arc::new(SchemaEngine::new(Arc::new(DatabaseDriver::new(
        polypanel::engine::TABLE,
    ))))
}

#[laravel::test]
async fn dynamic_store_supports_transactional_crud_search_filter_sort_soft_deletes_and_reindex(_app: Application) {
    let engine = db_engine();
    let schema = engine
        .register_schema(
            "admin.supplier-evaluations",
            supplier_schema("supplier-evaluations"),
            "builder",
            "published",
        )
        .await
        .unwrap()
        .record;

    let store = DynamicRecordStore::new(Arc::clone(&engine));

    let make_payload = |name: &str, score: i64, status: &str, preferred: bool| -> Map<String, Value> {
        let mut map = Map::new();
        map.insert("supplier_name".into(), json!(name));
        map.insert("quality_score".into(), json!(score));
        map.insert("status".into(), json!(status));
        map.insert("is_preferred".into(), json!(preferred));
        map
    };

    let acme = store
        .create(
            &schema,
            &make_payload("Acme Roasters", 92, "approved", true),
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let nile = store
        .create(
            &schema,
            &make_payload("Nile Logistics", 78, "pending", false),
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let cairo = store
        .create(
            &schema,
            &make_payload("Cairo Packaging", 99, "approved", true),
            None,
            None,
            None,
        )
        .await
        .unwrap();

    // Index rows were written atomically.
    assert!(
        laravel::db::table("dynamic_record_indexes")
            .filter(col("schema_key").eq("admin.supplier-evaluations"))
            .count()
            .await
            .unwrap()
            >= 9
    );

    // Search via dynamic_record_indexes.
    let searched = store
        .paginate(
            &schema,
            &DynamicQuery {
                search: "Nile".into(),
                per_page: 10,
                page: 1,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(searched["total"], 1);
    assert_eq!(searched["data"][0]["supplier_name"], "Nile Logistics");

    // Filter by select + ternary and sort numerically descending.
    let mut filters = HashMap::new();
    filters.insert("status".into(), "approved".into());
    filters.insert("is_preferred".into(), "true".into());
    let filtered = store
        .paginate(
            &schema,
            &DynamicQuery {
                sort: Some("quality_score".into()),
                descending: true,
                per_page: 10,
                page: 1,
                filters,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(filtered["total"], 2);
    assert_eq!(filtered["data"][0]["supplier_name"], "Cairo Packaging");
    assert_eq!(filtered["data"][1]["supplier_name"], "Acme Roasters");

    // Soft delete, inspect trashed=only, restore, then force delete (removing indexes too).
    let nile_id = nile["id"].as_i64().unwrap();
    assert!(store.delete(&schema.key, nile_id, true).await.unwrap());
    assert!(store.find(&schema.key, nile_id, false).await.unwrap().is_none());

    let mut trashed_filters = HashMap::new();
    trashed_filters.insert("trashed".into(), "only".into());
    let trashed_page = store
        .paginate(
            &schema,
            &DynamicQuery {
                per_page: 10,
                page: 1,
                filters: trashed_filters,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(trashed_page["total"], 1);
    assert_eq!(trashed_page["data"][0]["id"], nile_id);

    assert!(store.restore(&schema.key, nile_id).await.unwrap());
    assert!(store.find(&schema.key, nile_id, false).await.unwrap().is_some());

    assert!(store.force_delete(&schema.key, nile_id).await.unwrap());
    assert_eq!(
        laravel::db::table("dynamic_record_indexes")
            .filter(col("record_id").eq(nile_id))
            .count()
            .await
            .unwrap(),
        0
    );

    // Wipe indexes and verify reindex rebuilds them cleanly.
    laravel::db::table("dynamic_record_indexes").delete().await.unwrap();
    let rebuilt = store.reindex(Some(&schema.key)).await.unwrap();
    assert_eq!(rebuilt, 2);

    let after_reindex = store
        .paginate(
            &schema,
            &DynamicQuery {
                search: "Cairo".into(),
                per_page: 10,
                page: 1,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(after_reindex["total"], 1);
    assert_eq!(after_reindex["data"][0]["id"], cairo["id"]);

    // Bulk delete & bulk restore.
    let ids = vec![acme["id"].as_i64().unwrap(), cairo["id"].as_i64().unwrap()];
    assert_eq!(store.bulk_delete(&schema.key, &ids, true).await.unwrap(), 2);
    assert_eq!(store.bulk_restore(&schema.key, &ids).await.unwrap(), 2);
    assert_eq!(store.bulk_force_delete(&schema.key, &ids).await.unwrap(), 2);
}

#[laravel::test]
async fn hybrid_panel_serves_published_dynamic_modules_and_keeps_code_resource_precedence(app: Application) {
    let staff = staff().await;
    let engine = db_engine();

    // Register a published dynamic module, a draft module (must stay hidden), and a colliding slug ("products").
    engine
        .register_schema(
            "admin.supplier-evaluations",
            supplier_schema("supplier-evaluations"),
            "builder",
            "published",
        )
        .await
        .unwrap();
    engine
        .register_schema("admin.draft-notes", supplier_schema("draft-notes"), "builder", "draft")
        .await
        .unwrap();
    engine
        .register_schema(
            "admin.products-override",
            supplier_schema("products"),
            "builder",
            "published",
        )
        .await
        .unwrap();

    // Draft module is not served.
    app.get("/admin/draft-notes").acting_as(&staff).await.assert_not_found();

    // Traditional code-defined `ProductResource` still wins for `/admin/products`.
    app.get("/admin/products")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .component("PolyPanel/ListRecords")
        .equals("resource.pluralLabel", "Products");

    // Published dynamic module appears in the sidebar and renders `ListRecords`.
    let list = app.get("/admin/supplier-evaluations").acting_as(&staff).await;
    let inertia = list.assert_inertia();
    inertia
        .component("PolyPanel/ListRecords")
        .equals("resource.slug", "supplier-evaluations")
        .equals("resource.pluralLabel", "Supplier Evaluations")
        .equals("records.total", 0);

    let nav_labels: Vec<String> = inertia
        .prop("panel.navigation")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["label"].as_str().map(str::to_owned))
        .collect();
    assert!(nav_labels.contains(&"Supplier Evaluations".to_owned()));
    assert!(!nav_labels.contains(&"Draft Notes".to_owned()));

    // Create page renders with defaults.
    app.get("/admin/supplier-evaluations/create")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .component("PolyPanel/CreateRecord")
        .equals("record.status", "pending");

    // Invalid payload returns 422 / validation errors (e.g. score > 100 and missing conditional rejection_reason).
    app.post("/admin/supplier-evaluations")
        .acting_as(&staff)
        .header("Accept", "application/json")
        .json(json!({
            "supplier_name": "Bad Co",
            "quality_score": 150,
            "status": "rejected"
        }))
        .await
        .assert_status(422);

    // Valid payload saves cleanly and strips unknown keys.
    app.post("/admin/supplier-evaluations")
        .acting_as(&staff)
        .json(json!({
            "supplier_name": "Atlas Coffee",
            "quality_score": "95",
            "status": "approved",
            "is_preferred": true,
            "injected_field": "must_be_stripped"
        }))
        .await
        .assert_redirect_to("/admin/supplier-evaluations");

    let after_create = app
        .get("/admin/supplier-evaluations?search=Atlas")
        .acting_as(&staff)
        .await;
    let list_props = after_create.assert_inertia();
    list_props
        .equals("records.total", 1)
        .equals("records.data.0.supplier_name", "Atlas Coffee")
        .equals("records.data.0.quality_score", 95);
    assert!(list_props.prop("records.data.0.injected_field").is_none());

    let id = list_props.prop("records.data.0.id").unwrap().as_i64().unwrap();

    // View page renders mirrored infolist.
    app.get(format!("/admin/supplier-evaluations/{id}"))
        .acting_as(&staff)
        .await
        .assert_inertia()
        .component("PolyPanel/ViewRecord")
        .equals("recordTitle", "Atlas Coffee")
        .equals("record.supplier_name", "Atlas Coffee");

    // Edit page & update.
    app.get(format!("/admin/supplier-evaluations/{id}/edit"))
        .acting_as(&staff)
        .await
        .assert_inertia()
        .component("PolyPanel/EditRecord")
        .equals("record.supplier_name", "Atlas Coffee");

    app.put(format!("/admin/supplier-evaluations/{id}"))
        .acting_as(&staff)
        .json(json!({
            "supplier_name": "Atlas Coffee Ltd",
            "quality_score": 98,
            "status": "approved",
            "is_preferred": true
        }))
        .await
        .assert_redirect_to("/admin/supplier-evaluations");

    app.get(format!("/admin/supplier-evaluations/{id}"))
        .acting_as(&staff)
        .await
        .assert_inertia()
        .equals("record.supplier_name", "Atlas Coffee Ltd")
        .equals("record.quality_score", 98);

    // Soft delete, restore, then force delete.
    app.delete(format!("/admin/supplier-evaluations/{id}"))
        .acting_as(&staff)
        .await
        .assert_redirect_to("/admin/supplier-evaluations");
    app.get("/admin/supplier-evaluations")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .equals("records.total", 0);

    app.post(format!("/admin/supplier-evaluations/{id}/restore"))
        .acting_as(&staff)
        .await
        .assert_status(302);
    app.get("/admin/supplier-evaluations")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .equals("records.total", 1);

    app.delete(format!("/admin/supplier-evaluations/{id}/force"))
        .acting_as(&staff)
        .await
        .assert_redirect_to("/admin/supplier-evaluations");
    app.get("/admin/supplier-evaluations")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .equals("records.total", 0);
}
