//! Integration tests for Stage M3 in Rust:
//! - Visual Module Builder API (`draft`, `preview`, `publish`, `rollback`, `versions`, `SchemaLinter` 422)
//! - Declarative Logic (`computed` Expression AST, `workflows` actions + illegal transition 422, `upcast` v1 -> v2)
//! - Hybrid Relations (`dynamic <-> dynamic` and `dynamic <-> SQL table`)

use std::sync::Arc;

use app::models::User;
use laravel::db::Values;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::dynamic::DynamicRecordStore;
use polypanel::engine::{DatabaseDriver, SchemaEngine};
use serde_json::{Map, Value};

async fn staff() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

fn invoice_schema(label: &str) -> Value {
    json!({
        "panel": "admin",
        "resource": {
            "slug": "smart-invoices",
            "label": label,
            "pluralLabel": "Smart Invoices",
            "softDeletes": true
        },
        "form": {
            "columns": 2,
            "fields": [
                { "name": "invoice_no", "kind": "text", "label": "Invoice #", "required": true, "indexed": true },
                {
                    "name": "supplier_id",
                    "kind": "select",
                    "label": "Supplier",
                    "required": false,
                    "relation": { "target": "dynamic", "schema_key": "suppliers", "title_field": "name" }
                },
                {
                    "name": "owner_id",
                    "kind": "select",
                    "label": "Owner",
                    "required": false,
                    "relation": { "target": "table", "table": "users", "value_column": "id", "title_column": "name" }
                },
                { "name": "quantity", "kind": "number", "label": "Quantity", "required": true, "min": 1 },
                { "name": "unit_price", "kind": "number", "label": "Unit Price", "required": true, "min": 0 },
                {
                    "name": "total_amount",
                    "kind": "number",
                    "label": "Total",
                    "required": false,
                    "readOnly": true,
                    "indexed": true,
                    "computed": {
                        "op": "round",
                        "precision": 2,
                        "args": [{
                            "op": "mul",
                            "args": [
                                { "op": "field", "name": "quantity" },
                                { "op": "field", "name": "unit_price" }
                            ]
                        }]
                    }
                },
                {
                    "name": "status",
                    "kind": "select",
                    "label": "Status",
                    "required": true,
                    "indexed": true,
                    "default": "draft",
                    "options": [
                        { "value": "draft", "label": "Draft" },
                        { "value": "approved", "label": "Approved" }
                    ]
                }
            ]
        },
        "table": {
            "searchable": true,
            "columns": [
                { "name": "invoice_no", "label": "Invoice #", "sortable": true, "searchable": true, "format": { "type": "text" } },
                { "name": "total_amount", "label": "Total", "sortable": true, "searchable": false, "format": { "type": "money", "currency": "USD" } },
                { "name": "status", "label": "Status", "sortable": true, "searchable": false, "format": { "type": "badge", "colors": [] } }
            ],
            "filters": []
        },
        "workflows": {
            "field": "status",
            "initial": "draft",
            "transitions": [
                { "name": "approve", "label": "Approve Invoice", "from": ["draft"], "to": "approved", "color": "success" }
            ]
        },
        "upcast": [
            { "from_version": 1, "rename": { "amount": "unit_price" }, "defaults": { "quantity": 1, "status": "draft" } }
        ]
    })
}

#[laravel::test]
async fn builder_api_declarative_logic_workflows_upcast_and_hybrid_relations(app: Application) {
    let user = staff().await;

    // 1. Studio page renders Inertia component `PolyPanel/ModuleBuilder`.
    app.get("/admin/builder")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("PolyPanel/ModuleBuilder")
        .equals("builderUrl", "/admin/builder");

    // 2. Builder API rejects unsafe XSS payload via SchemaLinter (422).
    app.post("/admin/builder/modules")
        .acting_as(&user)
        .header("Accept", "application/json")
        .json(json!({
            "schema_key": "evil_mod",
            "status": "draft",
            "schema": {
                "form": {
                    "columns": 1,
                    "fields": [{ "name": "x", "kind": "text", "label": "<script>alert(1)</script>" }]
                }
            }
        }))
        .await
        .assert_status(422);

    // 3. Create draft v1, run server dry-run preview (computed AST without saving), publish v2, update v3, rollback to v1 (v4).
    let created: Value = app
        .post("/admin/builder/modules")
        .acting_as(&user)
        .json(json!({
            "schema_key": "smart_invoices",
            "status": "draft",
            "schema": invoice_schema("Draft Invoice")
        }))
        .await
        .assert_status(201)
        .json();
    assert_eq!(created["module"]["version"], 1);
    assert_eq!(created["module"]["status"], "draft");

    let preview: Value = app
        .post("/admin/builder/modules/smart_invoices/preview")
        .acting_as(&user)
        .json(json!({
            "payload": {
                "invoice_no": "INV-001",
                "quantity": 3,
                "unit_price": 12.5,
                "status": "draft"
            }
        }))
        .await
        .assert_ok()
        .json();
    assert_eq!(preview["valid"], true);
    assert_eq!(preview["computed"]["total_amount"], json!(37.5));

    let published: Value = app
        .post("/admin/builder/modules/smart_invoices/publish")
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_ok()
        .json();
    assert_eq!(published["module"]["version"], 2);
    assert_eq!(published["module"]["status"], "published");

    app.post("/admin/builder/modules")
        .acting_as(&user)
        .json(json!({
            "schema_key": "smart_invoices",
            "status": "published",
            "schema": invoice_schema("Updated Invoice")
        }))
        .await
        .assert_ok();

    let rolled: Value = app
        .post("/admin/builder/modules/smart_invoices/rollback")
        .acting_as(&user)
        .json(json!({ "version": 1 }))
        .await
        .assert_ok()
        .json();
    assert_eq!(rolled["module"]["version"], 4);
    assert_eq!(rolled["schema"]["resource"]["label"], "Draft Invoice");

    let shown: Value = app
        .get("/admin/builder/modules/smart_invoices")
        .acting_as(&user)
        .await
        .assert_ok()
        .json();
    assert_eq!(shown["versions"].as_array().unwrap().len(), 4);

    // 4. Seed a dynamic `suppliers` module + record to verify Hybrid Relations (dynamic <-> dynamic + dynamic <-> SQL `users`).
    let engine = Arc::new(SchemaEngine::new(Arc::new(DatabaseDriver::default())));
    let suppliers = engine
        .register_schema(
            "suppliers",
            json!({
                "panel": "admin",
                "resource": { "slug": "suppliers", "label": "Supplier", "pluralLabel": "Suppliers" },
                "form": { "columns": 1, "fields": [{ "name": "name", "kind": "text", "label": "Name", "required": true }] },
                "table": { "columns": [{ "name": "name", "label": "Name", "format": { "type": "text" } }] }
            }),
            "builder",
            "published",
        )
        .await
        .unwrap()
        .record;

    let store = DynamicRecordStore::new(Arc::clone(&engine));
    let mut sup_payload = Map::new();
    sup_payload.insert("name".to_owned(), json!("Nile Logistics"));
    let sup_row = store.create(&suppliers, &sup_payload, None, None, None).await.unwrap();

    let create_page = app.get("/admin/smart-invoices/create").acting_as(&user).await;
    create_page.assert_ok();
    let form_fields = create_page
        .assert_inertia()
        .prop("form.fields")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(form_fields[1]["options"][0]["label"], "Nile Logistics");
    assert!(!form_fields[2]["options"].as_array().unwrap().is_empty());

    // 5. Create dynamic invoice -> computed `total_amount` persisted & indexed, workflow transition enforced!
    app.post("/admin/smart-invoices")
        .acting_as(&user)
        .json(json!({
            "invoice_no": "INV-200",
            "supplier_id": sup_row["id"].to_string(),
            "quantity": 4,
            "unit_price": 25.25,
            "status": "draft"
        }))
        .await
        .assert_redirect_to("/admin/smart-invoices");

    let list_page = app.get("/admin/smart-invoices").acting_as(&user).await;
    list_page.assert_ok();
    let rows = list_page
        .assert_inertia()
        .prop("records.data")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["total_amount"], json!(101));
    let record_id = rows[0]["id"].as_i64().unwrap();

    app.post("/admin/smart-invoices/actions/record/workflow:approve")
        .acting_as(&user)
        .json(json!({ "_record": record_id }))
        .await
        .assert_redirect_to("/admin/smart-invoices");

    let updated = store.find("smart_invoices", record_id, false).await.unwrap().unwrap();
    assert_eq!(updated["status"], "approved");
    assert_eq!(updated["_hiddenActions"], json!(["workflow:approve"]));

    // Repeating illegal workflow transition returns 422.
    app.post("/admin/smart-invoices/actions/record/workflow:approve")
        .acting_as(&user)
        .header("Accept", "application/json")
        .json(json!({ "_record": record_id }))
        .await
        .assert_status(422);

    // 6. Legacy v1 record automatically upcasts (`amount` -> `unit_price`, default `quantity=1`) & computes `total_amount`!
    let now = laravel::time::Timestamp::now().to_string();
    let legacy_id = laravel::db::table("dynamic_records")
        .insert_get_id(
            Values::new()
                .set("schema_key", "smart_invoices")
                .set("schema_version", 1_i64)
                .set("payload", r#"{"invoice_no":"INV-LEGACY","amount":50}"#)
                .set("created_at", now.as_str())
                .set("updated_at", now.as_str()),
            "id",
        )
        .await
        .unwrap();

    let upcasted = store.find("smart_invoices", legacy_id, false).await.unwrap().unwrap();
    assert_eq!(upcasted["unit_price"], json!(50));
    assert_eq!(upcasted["quantity"], json!(1));
    assert_eq!(upcasted["total_amount"], json!(50));
    assert_eq!(upcasted["status"], json!("draft"));
}
