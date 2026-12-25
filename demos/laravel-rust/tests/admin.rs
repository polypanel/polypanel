use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

/// A verified staff user to sign in to the panel with.
async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

/// What Inertia's client sends with each visit, so validation errors redirect back.
const INERTIA_ACCEPT: &str = "text/html, application/xhtml+xml";

#[laravel::test]
async fn the_dashboard_shows_stats_and_navigation(app: Application) {
    let admin = admin().await;
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("PolyPanel/Dashboard")
        .equals("panel.brandName", "PolyPanel Store")
        .has_count("panel.navigation", 8)
        .equals("widgets.0.label", "Products")
        .equals("widgets.0.value", 5)
        .equals("widgets.1.value", 3)
        .equals("widgets.3.value", 7);
}

#[laravel::test]
async fn the_list_page_paginates_sorts_and_casts_booleans(app: Application) {
    let admin = admin().await;
    app.get("/admin/products")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("PolyPanel/ListRecords")
        .equals("resource.label", "Product")
        .equals("records.total", 5)
        .equals("query.sort", "name")
        .equals("records.data.0.name", "4K Monitor")
        .equals("records.data.0.is_featured", true)
        .has("records.data.0.sku")
        .missing("records.data.0.description");
}

#[laravel::test]
async fn the_list_page_searches_filters_and_ignores_unknown_sorts(app: Application) {
    let admin = admin().await;
    app.get("/admin/products?search=keyboard&sort=password&direction=desc")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.total", 2)
        .equals("query.sort", "name");

    app.get("/admin/products?filters[status]=published&filters[is_featured]=true")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.total", 2);

    app.get("/admin/products?sort=price&direction=desc")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.data.0.sku", "MN-003");
}

#[laravel::test]
async fn unknown_resources_are_not_found(app: Application) {
    let admin = admin().await;
    app.get("/admin/nothing").acting_as(&admin).await.assert_not_found();
    app.get("/admin/products/999999/edit")
        .acting_as(&admin)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn the_create_page_sends_the_form_schema_and_defaults(app: Application) {
    let admin = admin().await;
    app.get("/admin/products/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("PolyPanel/CreateRecord")
        .equals("form.columns", 3)
        .equals("form.fields.0.kind", "section")
        .equals("form.fields.0.label", "Product")
        .equals("form.fields.0.schema.1.label", "SKU")
        .equals("form.fields.0.schema.1.required", true)
        .equals("form.fields.1.schema.1.schema.0.name", "status")
        .equals("record.status", "draft")
        .equals("record.is_featured", false);
}

#[laravel::test]
async fn creating_a_record_validates_then_saves(app: Application) {
    let admin = admin().await;
    app.post("/admin/products")
        .acting_as(&admin)
        .from("/admin/products/create")
        .json(json!({ "name": "", "sku": "KB-001", "price": -1, "stock": 1, "status": "unknown" }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["name", "sku", "price", "status"]);

    app.post("/admin/products")
        .acting_as(&admin)
        .json(json!({
            "name": "USB Hub",
            "sku": "HB-010",
            "price": "24.90",
            "stock": 15,
            "status": "published",
            "is_featured": true,
        }))
        .await
        .assert_redirect_to("/admin/products");

    app.assert_database_has(
        "products",
        json!({ "sku": "HB-010", "price": 24.9, "stock": 15, "is_featured": true, "description": null }),
    )
    .await;
}

#[laravel::test]
async fn editing_a_record_keeps_its_own_unique_value(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/customers?search=sara").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    inertia.has_count("records.data", 1);
    let id = inertia.prop("records.data.0.id").cloned().unwrap();

    app.get(format!("/admin/customers/{id}/edit"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("PolyPanel/EditRecord")
        .equals("recordTitle", "Sara Ali")
        .equals("record.is_active", true);

    app.put(format!("/admin/customers/{id}"))
        .acting_as(&admin)
        .json(json!({ "name": "Sara A.", "email": "sara@example.com", "country": "SA", "is_active": false }))
        .await
        .assert_redirect_to("/admin/customers");

    app.assert_database_has(
        "customers",
        json!({ "name": "Sara A.", "country": "SA", "is_active": false }),
    )
    .await;

    app.put(format!("/admin/customers/{id}"))
        .acting_as(&admin)
        .from(&format!("/admin/customers/{id}/edit"))
        .json(json!({ "name": "Sara", "email": "john@example.com" }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["email"]);
}

#[laravel::test]
async fn records_can_be_deleted_one_at_a_time_or_in_bulk(app: Application) {
    let admin = admin().await;
    let page = app
        .get("/admin/products?sort=price&direction=asc")
        .acting_as(&admin)
        .await;
    let inertia = page.assert_inertia();
    let cheapest = inertia.prop("records.data.0.id").cloned().unwrap();
    let next = inertia.prop("records.data.1.id").cloned().unwrap();
    let third = inertia.prop("records.data.2.id").cloned().unwrap();

    app.delete(format!("/admin/products/{cheapest}"))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/products");
    app.assert_database_count("products", 4).await;

    app.post("/admin/products/bulk-delete")
        .acting_as(&admin)
        .json(json!({ "ids": [next, third] }))
        .await
        .assert_redirect_to("/admin/products");
    app.assert_database_count("products", 2).await;
}

#[laravel::test]
async fn related_columns_are_joined_searched_sorted_and_filtered(app: Application) {
    let admin = admin().await;
    app.get("/admin/products?sort=category.name&direction=desc")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.data.0.category.name", "Monitors")
        .has_count("table.filters.1.options", 3)
        .equals("table.filters.1.options.0.label", "Keyboards");

    app.get("/admin/products?search=mice")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.total", 2);

    let page = app
        .get("/admin/catalog/categories?search=monitors")
        .acting_as(&admin)
        .await;
    let monitors = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();

    app.get(format!("/admin/products?filters[category_id]={monitors}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.total", 1)
        .equals("records.data.0.sku", "MN-003");
}

#[laravel::test]
async fn relationship_selects_load_options_and_validate_keys(app: Application) {
    let admin = admin().await;
    app.get("/admin/products/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("form.fields.0.schema.2.name", "category_id")
        .equals("form.fields.0.schema.2.numericOptions", true)
        .equals("form.fields.0.schema.2.searchable", true)
        .equals("form.fields.0.schema.2.remote", true)
        .missing("form.fields.0.schema.2.options");

    // A remote select searches the related table as the user types.
    let found = app
        .get("/admin/products/options/category_id?search=ic")
        .acting_as(&admin)
        .await
        .assert_ok()
        .json();
    let options = found["options"].as_array().unwrap();
    assert_eq!(options.len(), 1);
    assert_eq!(options[0]["label"], "Mice");
    let mice = options[0]["value"].as_str().unwrap().parse::<i64>().unwrap();

    // ...and labels the values a form starts with.
    let labeled = app
        .get(format!("/admin/products/options/category_id?values={mice}"))
        .acting_as(&admin)
        .await
        .json();
    assert_eq!(labeled["options"][0]["label"], "Mice");
    app.get("/admin/products/options/name")
        .acting_as(&admin)
        .await
        .assert_not_found();

    app.post("/admin/products").acting_as(&admin)
        .from("/admin/products/create")
        .json(json!({ "name": "Trackball", "sku": "TB-1", "category_id": 999999, "price": 1, "stock": 1, "status": "draft" }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["category_id"]);

    app.post("/admin/products").acting_as(&admin)
        .json(json!({ "name": "Trackball", "sku": "TB-1", "category_id": mice, "price": 1, "stock": 1, "status": "draft" }))
        .await
        .assert_redirect_to("/admin/products");

    app.assert_database_has("products", json!({ "sku": "TB-1", "category_id": mice }))
        .await;
}

#[laravel::test]
async fn fields_inside_wizard_steps_are_validated_and_saved(app: Application) {
    let admin = admin().await;
    app.get("/admin/customers/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("form.fields.0.kind", "wizard")
        .equals("form.fields.0.schema.1.label", "Address")
        .equals("form.fields.0.schema.1.schema.0.name", "country")
        .equals("record.is_active", true);

    app.post("/admin/customers")
        .acting_as(&admin)
        .from("/admin/customers/create")
        .json(json!({ "name": "Mona", "email": "not-an-email", "country": "XX" }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["email", "country"]);

    app.post("/admin/customers")
        .acting_as(&admin)
        .json(json!({ "name": "Mona", "email": "mona@example.com", "country": "EG", "is_active": true }))
        .await
        .assert_redirect_to("/admin/customers");

    app.assert_database_has("customers", json!({ "email": "mona@example.com", "country": "EG" }))
        .await;
}

#[laravel::test]
async fn list_and_repeater_fields_are_validated_and_round_trip_as_json(app: Application) {
    let admin = admin().await;
    app.post("/admin/products")
        .acting_as(&admin)
        .from("/admin/products/create")
        .json(json!({
            "name": "Desk Lamp",
            "sku": "DL-001",
            "price": 30,
            "stock": 4,
            "status": "draft",
            "color": "yellow",
            "channels": ["web", "space"],
            "shipping": "teleport",
            "variants": [{ "name": "Small", "sku": "DL-001-S" }, { "name": "", "sku": "DL-001-L", "price": -5 }],
        }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["color", "channels.1", "shipping", "variants.1.name", "variants.1.price"]);

    app.post("/admin/products")
        .acting_as(&admin)
        .json(json!({
            "name": "Desk Lamp",
            "sku": "DL-001",
            "price": 30,
            "stock": 4,
            "status": "draft",
            "color": "#f59e0b",
            "tags": ["lighting", "office"],
            "channels": ["web", "retail"],
            "shipping": "express",
            "requires_age_check": true,
            "attributes": { "Wattage": "8W", "Cable": "1.5m" },
            "variants": [{ "name": "Small", "sku": "DL-001-S", "price": 25 }],
            "notes": "**Fragile**",
        }))
        .await
        .assert_redirect_to("/admin/products");

    app.assert_database_has(
        "products",
        json!({ "sku": "DL-001", "color": "#f59e0b", "shipping": "express", "requires_age_check": true }),
    )
    .await;

    let page = app.get("/admin/products?search=desk+lamp").acting_as(&admin).await;
    let id = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();

    app.get(format!("/admin/products/{id}/edit"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("record.tags", json!(["lighting", "office"]))
        .equals("record.channels.1", "retail")
        .equals("record.attributes.Wattage", "8W")
        .equals("record.variants.0.sku", "DL-001-S")
        .equals("record.requires_age_check", true);

    app.get("/admin/products/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("record.tags", json!([]))
        .equals("record.attributes", json!({}))
        .equals("record.shipping", "standard");
}

#[laravel::test]
async fn the_view_page_shows_the_infolist_with_related_records(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/products?search=4k").acting_as(&admin).await;
    let id = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();

    app.get(format!("/admin/products/{id}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("PolyPanel/ViewRecord")
        .equals("recordTitle", "4K Monitor")
        .equals("resource.canView", true)
        .equals("record.category.name", "Monitors")
        .equals("record.is_featured", true)
        .equals("infolist.fields.0.kind", "section")
        .equals("infolist.fields.0.schema.0.kind", "entry")
        .equals("infolist.fields.0.schema.1.entry.copyable", true)
        .equals("infolist.fields.0.schema.3.entry.format.type", "badge")
        .equals("infolist.fields.2.schema.1.schema.0.entry.format.type", "repeatable")
        .equals(
            "infolist.fields.2.schema.1.schema.0.schema.2.entry.format.currency",
            "USD",
        );

    app.get("/admin/products/999999")
        .acting_as(&admin)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn the_view_page_mirrors_the_form_when_there_is_no_infolist(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/customers?search=ahmed").acting_as(&admin).await;
    let id = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();

    app.get(format!("/admin/customers/{id}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("PolyPanel/ViewRecord")
        .equals("recordTitle", "Ahmed Hassan")
        .equals("record.is_active", true)
        // The form's wizard steps show as sections.
        .equals("infolist.fields.0.kind", "grid")
        .equals("infolist.fields.0.schema.0.kind", "section")
        .equals("infolist.fields.0.schema.0.schema.0.kind", "entry")
        .equals("infolist.fields.0.schema.0.schema.0.entry.format.type", "text")
        .equals("infolist.fields.0.schema.1.schema.0.name", "country")
        .has("infolist.fields.0.schema.1.schema.0.options")
        .equals("infolist.fields.0.schema.1.schema.2.name", "is_active")
        .equals("infolist.fields.0.schema.1.schema.2.entry.format.type", "boolean")
        .equals("infolist.fields.0.schema.0.schema.0.required", false);
}

async fn product_id(app: &Application, admin: &User, search: &str) -> serde_json::Value {
    let page = app
        .get(format!("/admin/products?search={search}"))
        .acting_as(admin)
        .await;
    page.assert_inertia().prop("records.data.0.id").cloned().unwrap()
}

#[laravel::test]
async fn record_actions_respect_visibility_and_validate_their_forms(app: Application) {
    let admin = admin().await;
    app.get("/admin/products?sort=name")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("table.actions.0.name", "publish")
        .equals("table.actions.0.requiresConfirmation", true)
        .equals("table.actions.1.form.fields.0.name", "box")
        .equals("table.actions.1.form.fields.0.live", "change")
        .equals("table.actions.1.form.fields.1.name", "quantity")
        .equals("table.actions.2.name", "attach_file")
        .equals("table.headerActions.0.name", "quick_add")
        .equals("table.headerActions.2.name", "archive_drafts")
        .equals("table.headerActions.2.color", "danger")
        // "4K Monitor" is a draft; "Gaming Mouse" (third by name) is published, so it can't be published again.
        .missing("records.data.0._hiddenActions")
        .equals("records.data.2._hiddenActions", json!(["publish"]));

    let monitor = product_id(&app, &admin, "4k").await;
    app.post("/admin/products/actions/record/publish")
        .acting_as(&admin)
        .from("/admin/products")
        .json(json!({ "_record": monitor }))
        .await
        .assert_redirect_to("/admin/products");
    app.assert_database_has("products", json!({ "sku": "MN-003", "status": "published" }))
        .await;

    app.post("/admin/products/actions/record/publish")
        .acting_as(&admin)
        .json(json!({ "_record": monitor }))
        .await
        .assert_status(403);

    app.post("/admin/products/actions/record/restock")
        .acting_as(&admin)
        .from("/admin/products")
        .json(json!({ "_record": monitor, "quantity": 0 }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["quantity"]);

    app.post("/admin/products/actions/record/restock")
        .acting_as(&admin)
        .json(json!({ "_record": monitor, "quantity": "5" }))
        .await
        .assert_redirect();
    app.assert_database_has("products", json!({ "sku": "MN-003", "stock": 13 }))
        .await;

    app.get(format!("/admin/products/{monitor}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("actions.1.name", "restock")
        .equals("hiddenActions", json!(["publish"]));
}

#[laravel::test]
async fn bulk_and_header_actions_run_on_their_records(app: Application) {
    let admin = admin().await;
    let mouse = product_id(&app, &admin, "wireless").await;
    let keyboard = product_id(&app, &admin, "ergonomic").await;

    app.post("/admin/products/actions/bulk/change_status")
        .acting_as(&admin)
        .json(json!({ "_ids": [mouse, keyboard], "status": "draft" }))
        .await
        .assert_redirect();
    app.assert_database_has("products", json!({ "sku": "MS-002", "status": "draft" }))
        .await;
    app.assert_database_has("products", json!({ "sku": "KB-004", "status": "draft" }))
        .await;

    app.post("/admin/products/actions/bulk/feature")
        .acting_as(&admin)
        .json(json!({ "_ids": [] }))
        .await
        .assert_status(422);

    app.post("/admin/products/actions/header/archive_drafts")
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_redirect();
    for sku in ["MS-002", "KB-004", "MN-003"] {
        app.assert_database_has("products", json!({ "sku": sku, "status": "archived" }))
            .await;
    }
    app.assert_database_has("products", json!({ "sku": "KB-001", "status": "published" }))
        .await;

    app.post("/admin/products/actions/header/missing")
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_not_found();
    app.post("/admin/products/actions/elsewhere/publish")
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn policies_decide_per_viewer_and_per_record(app: Application) {
    let admin = admin().await;

    // Only staff can add categories.
    let visitor = create!(User::factory() { email: "visitor@example.org" }).await.unwrap();
    app.get("/admin/catalog/categories")
        .acting_as(&visitor)
        .await
        .assert_inertia()
        .equals("resource.canCreate", false);
    app.get("/admin/catalog/categories/create")
        .acting_as(&visitor)
        .await
        .assert_status(403);
    app.post("/admin/catalog/categories")
        .acting_as(&visitor)
        .json(json!({ "name": "Speakers" }))
        .await
        .assert_status(403);
    app.get("/admin/catalog/categories/create")
        .acting_as(&admin)
        .await
        .assert_ok();

    // Active customers can't be deleted, alone or in bulk.
    app.get("/admin/customers?sort=name")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.data.0.name", "Ahmed Hassan")
        .equals("records.data.0._can.delete", false)
        .equals("records.data.0._can.edit", true);

    let page = app.get("/admin/customers?sort=name").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let ids: Vec<serde_json::Value> = (0..3)
        .map(|index| inertia.prop(&format!("records.data.{index}.id")).cloned().unwrap())
        .collect();

    app.delete(format!("/admin/customers/{}", ids[0]))
        .acting_as(&admin)
        .await
        .assert_status(403);

    let inactive = ids[2].clone();
    app.put(format!("/admin/customers/{inactive}"))
        .acting_as(&admin)
        .json(json!({ "name": "Sara Ali", "email": "sara@example.com", "is_active": false }))
        .await
        .assert_redirect();
    app.post("/admin/customers/bulk-delete")
        .acting_as(&admin)
        .json(json!({ "ids": ids }))
        .await
        .assert_redirect();
    app.assert_database_has("customers", json!({ "name": "Ahmed Hassan" }))
        .await;
    app.assert_database_missing("customers", json!({ "name": "Sara Ali", "deleted_at": null }))
        .await;
}

#[laravel::test]
async fn soft_deleted_records_go_to_the_trash(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/customers?search=sara").acting_as(&admin).await;
    let id = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();

    // Deleting a soft-deleting resource only sets `deleted_at`.
    app.put(format!("/admin/customers/{id}"))
        .acting_as(&admin)
        .json(json!({ "name": "Sara Ali", "email": "sara@example.com", "is_active": false }))
        .await
        .assert_redirect();
    app.delete(format!("/admin/customers/{id}"))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/customers");
    app.assert_database_has("customers", json!({ "name": "Sara Ali" }))
        .await;

    // The trashed filter hides, includes, or only shows trashed records.
    app.get("/admin/customers?search=sara")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.total", 0)
        .equals("resource.softDeletes", true);
    app.get("/admin/customers?search=sara&filters[trashed]=with")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.total", 1);
    app.get("/admin/customers?filters[trashed]=only")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.total", 1)
        .equals("records.data.0.name", "Sara Ali")
        .equals("records.data.0._can.restore", true)
        .equals("records.data.0._can.edit", false);

    // Trashed records can be viewed, but not edited.
    app.get(format!("/admin/customers/{id}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("resource.trashed", true)
        .equals("resource.canRestore", true);
    app.get(format!("/admin/customers/{id}/edit"))
        .acting_as(&admin)
        .await
        .assert_status(403);

    // Restore brings it back; force delete removes it for good.
    app.post(format!("/admin/customers/{id}/restore"))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.assert_database_has("customers", json!({ "name": "Sara Ali", "deleted_at": null }))
        .await;
    app.delete(format!("/admin/customers/{id}/force"))
        .acting_as(&admin)
        .await
        .assert_status(403);

    app.post("/admin/customers/bulk-delete")
        .acting_as(&admin)
        .json(json!({ "ids": [id] }))
        .await
        .assert_redirect();
    app.post("/admin/customers/bulk-restore")
        .acting_as(&admin)
        .json(json!({ "ids": [id] }))
        .await
        .assert_redirect();
    app.assert_database_has("customers", json!({ "name": "Sara Ali", "deleted_at": null }))
        .await;
    app.post("/admin/customers/bulk-delete")
        .acting_as(&admin)
        .json(json!({ "ids": [id] }))
        .await
        .assert_redirect();
    app.post("/admin/customers/bulk-force-delete")
        .acting_as(&admin)
        .json(json!({ "ids": [id] }))
        .await
        .assert_redirect();
    app.assert_database_missing("customers", json!({ "name": "Sara Ali" }))
        .await;
}

#[laravel::test]
async fn hooks_can_fill_in_input_before_saving(app: Application) {
    let admin = admin().await;
    app.post("/admin/catalog/categories")
        .acting_as(&admin)
        .json(json!({ "name": "Gaming Chairs" }))
        .await
        .assert_redirect_to("/admin/catalog/categories");
    app.assert_database_has(
        "categories",
        json!({ "name": "Gaming Chairs", "slug": "gaming-chairs" }),
    )
    .await;
}

#[laravel::test]
async fn guests_are_sent_to_the_panel_login_and_back(app: Application) {
    let user = admin().await;

    let visit = app.get("/admin/products").await;
    visit.assert_redirect_to("/admin/login");
    app.get("/admin/customers")
        .header("Accept", "application/json")
        .await
        .assert_status(401);
    app.get("/admin/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("PolyPanel/Login")
        .equals("panel.brandName", "PolyPanel Store");

    app.post("/admin/login")
        .from("/admin/login")
        .with_cookies_from(&visit)
        .json(json!({ "email": user.email, "password": "wrong-password" }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["email"]);

    let login = app
        .post("/admin/login")
        .with_cookies_from(&visit)
        .json(json!({ "email": user.email, "password": "password" }))
        .await;
    login.assert_redirect_to("/admin/products");

    app.get("/admin")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("panel.account.logoutUrl", "/admin/logout");

    // Signed in, the login page goes to the dashboard.
    app.get("/admin/login")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin");
    app.post("/admin/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/login");
}

#[laravel::test]
async fn the_profile_page_changes_the_name_and_password(app: Application) {
    let user = admin().await;

    app.get("/admin/profile")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("PolyPanel/EditProfile")
        .equals("profile.email", user.email.as_str());

    app.put("/admin/profile")
        .acting_as(&user)
        .json(json!({ "name": "Panel Admin", "email": user.email }))
        .await
        .assert_redirect_to("/admin/profile");
    // A new email address waits for its link: see `demo/tests/safer_saving.rs`.
    app.assert_database_has("users", json!({ "name": "Panel Admin", "email": user.email }))
        .await;

    app.put("/admin/profile")
        .acting_as(&user)
        .from("/admin/profile")
        .json(json!({
            "name": "Panel Admin",
            "email": user.email,
            "current_password": "not-it",
            "password": "new-password",
            "password_confirmation": "new-password",
        }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["current_password"]);

    app.put("/admin/profile")
        .acting_as(&user)
        .json(json!({
            "name": "Panel Admin",
            "email": user.email,
            "current_password": "password",
            "password": "new-password",
            "password_confirmation": "new-password",
        }))
        .await
        .assert_redirect_to("/admin/profile");

    app.post("/admin/login")
        .json(json!({ "email": user.email, "password": "new-password" }))
        .await
        .assert_redirect_to("/admin");
}

#[laravel::test]
async fn the_dashboard_shows_charts_and_a_table(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    inertia
        .equals("widgets.0.type", "stat")
        .equals("widgets.0.value", 5)
        .equals("widgets.4.type", "chart")
        .equals("widgets.4.chartType", "line")
        .equals("widgets.4.period", "day")
        .equals("widgets.5.chartType", "doughnut")
        .equals("widgets.7.type", "table")
        .has_count("widgets.7.records", 5);
    let url = inertia
        .prop("widgets.7.records.0._url")
        .and_then(|url| url.as_str())
        .unwrap();
    assert!(url.starts_with("/admin/products/"));

    // Fourteen days, oldest first, with today's sign-up in the last one.
    let labels = inertia
        .prop("widgets.4.labels")
        .and_then(|labels| labels.as_array())
        .unwrap();
    assert_eq!(labels.len(), 14);
    let data: Vec<f64> = inertia
        .prop("widgets.4.data")
        .and_then(|data| data.as_array())
        .unwrap()
        .iter()
        .map(|value| value.as_f64().unwrap())
        .collect();
    assert_eq!(data.iter().sum::<f64>(), 7.0);
    assert_eq!(data[13], 1.0);
    assert_eq!(data[4], 2.0);

    // Statuses keep the order of their labels.
    let statuses = inertia.prop("widgets.5.labels").cloned().unwrap();
    assert_eq!(statuses, json!(["Draft", "Published", "Archived"]));
}

#[laravel::test]
async fn global_search_finds_records_across_resources(app: Application) {
    let admin = admin().await;
    let response = app
        .get("/admin/search?q=key")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    response.assert_ok();
    let body: serde_json::Value = response.json();
    let groups = body["results"].as_array().unwrap();
    let labels: Vec<&str> = groups.iter().map(|group| group["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["Products", "Categories"]);

    // Products match by name and by category, with their details and view URLs.
    let products = groups[0]["items"].as_array().unwrap();
    assert_eq!(products.len(), 2);
    assert_eq!(
        products[0]["details"][0],
        json!({ "label": "Category", "value": "Keyboards" })
    );
    assert!(products[0]["url"].as_str().unwrap().starts_with("/admin/products/"));

    // Customers match by email; trashed customers are left out.
    let response = app
        .get("/admin/search?q=sara%40example")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    let body: serde_json::Value = response.json();
    assert_eq!(body["results"][0]["items"][0]["title"], "Sara Ali");

    let empty = app
        .get("/admin/search?q=")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    assert_eq!(empty.json()["results"], json!([]));

    // Guests get a 401, not the login page.
    app.get("/admin/search?q=key")
        .header("Accept", "application/json")
        .await
        .assert_status(401);
}

#[laravel::test]
async fn tables_export_csv(app: Application) {
    let admin = admin().await;
    let response = app
        .get("/admin/products/export?sort=name&filters[status]=published")
        .acting_as(&admin)
        .await;
    response.assert_ok();
    assert!(response.header("content-type").unwrap().starts_with("text/csv"));
    assert!(response.header("content-disposition").unwrap().contains(".csv"));
    let body = response.text();
    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(lines.len(), 4, "{body}");
    assert!(lines[0].starts_with("Name,Category,"), "{body}");
    assert!(lines[1].starts_with("Gaming Mouse,Mice,"), "{body}");

    // Only the selected rows.
    let page = app.get("/admin/products?search=monitor").acting_as(&admin).await;
    let id = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();
    let body = app
        .get(format!("/admin/products/export?ids={id}"))
        .acting_as(&admin)
        .await
        .text();
    assert_eq!(body.lines().count(), 2);
    assert!(body.contains("4K Monitor"));

    // Tables that aren't exportable answer 403.
    app.get("/admin/catalog/categories/export")
        .acting_as(&admin)
        .await
        .assert_status(403);
}

#[laravel::test]
async fn columns_summarize_every_filtered_row(app: Application) {
    let admin = admin().await;
    app.get("/admin/products?per_page=10")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("summaries.stock.0.label", "Total")
        .equals("summaries.stock.0.value", 234);

    // The summaries follow the filters, not the page.
    app.get("/admin/products?filters[category_id]=1")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("summaries.stock.0.value", 42)
        .equals("summaries.price.0.label", "Average")
        .equals("summaries.price.0.value", 109.0);
}

#[laravel::test]
async fn reorderable_tables_save_the_dragged_order(app: Application) {
    let admin = admin().await;
    let names = |page: &laravel::testing::TestResponse| -> Vec<String> {
        let inertia = page.assert_inertia();
        (0..3)
            .map(|index| {
                inertia
                    .prop(&format!("records.data.{index}.name"))
                    .and_then(|name| name.as_str())
                    .unwrap()
                    .to_owned()
            })
            .collect()
    };
    let page = app.get("/admin/catalog/categories").acting_as(&admin).await;
    assert_eq!(names(&page), ["Keyboards", "Mice", "Monitors"]);
    page.assert_inertia()
        .equals("table.reorderColumn", "sort_order")
        .equals("resource.canReorder", true);
    let inertia = page.assert_inertia();
    let ids: Vec<serde_json::Value> = (0..3)
        .map(|index| inertia.prop(&format!("records.data.{index}.id")).cloned().unwrap())
        .collect();

    // Move Monitors to the top.
    app.post("/admin/catalog/categories/reorder")
        .acting_as(&admin)
        .json(json!({ "ids": [ids[2], ids[0], ids[1]] }))
        .await
        .assert_redirect();
    let page = app
        .get("/admin/catalog/categories?sort=sort_order&direction=asc")
        .acting_as(&admin)
        .await;
    assert_eq!(names(&page), ["Monitors", "Keyboards", "Mice"]);

    // A new category goes to the end.
    app.post("/admin/catalog/categories")
        .acting_as(&admin)
        .json(json!({ "name": "Speakers", "is_visible": true }))
        .await
        .assert_redirect();
    app.assert_database_has("categories", json!({ "name": "Speakers", "sort_order": 4 }))
        .await;

    // Tables that aren't reorderable answer 404.
    app.post("/admin/products/reorder")
        .acting_as(&admin)
        .json(json!({ "ids": [1] }))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn custom_pages_and_links_join_the_navigation(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/reports").acting_as(&admin).await;
    let inertia = page.assert_ok().assert_inertia();
    inertia
        .component("Admin/Reports")
        .equals("title", "Reports")
        .equals("countries.0.country", "EG")
        .equals("countries.0.customers", 3);
    let value = inertia.prop("inventoryValue").and_then(|value| value.as_f64()).unwrap();
    assert!((value - 18_973.92).abs() < 0.01, "{value}");

    // Ungrouped first, then Shop and Insights in the order the panel gave them.
    let labels: Vec<(String, Option<String>)> = inertia
        .prop("panel.navigation")
        .and_then(|items| items.as_array())
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["label"].as_str().unwrap().to_owned(),
                item["group"].as_str().map(str::to_owned),
            )
        })
        .collect();
    let names: Vec<&str> = labels.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        names,
        [
            "Customers",
            "Products",
            // Categories and collections, in the catalog cluster.
            "Catalog",
            "Coupons",
            "Reports",
            "Storefront",
            "Support panel",
            "Module Builder"
        ]
    );
    inertia
        .equals("panel.navigation.4.active", true)
        .equals("panel.navigation.5.external", true)
        .equals("panel.navigation.5.newTab", true);
}

#[laravel::test]
async fn the_panel_switches_to_arabic_and_right_to_left(app: Application) {
    let admin = admin().await;
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("panel.language.locale", "en")
        .equals("panel.language.direction", "ltr")
        .equals("panel.language.locales.1.code", "ar")
        .equals("panel.language.locales.1.label", "العربية");

    let switched = app
        .post("/admin/locale")
        .acting_as(&admin)
        .from("/admin/products")
        .json(json!({ "locale": "ar" }))
        .await;
    switched.assert_redirect_to("/admin/products");

    app.get("/admin/products")
        .acting_as(&admin)
        .with_cookies_from(&switched)
        .await
        .assert_inertia()
        .equals("panel.language.locale", "ar")
        .equals("panel.language.direction", "rtl")
        .equals("panel.language.translations.Products", "المنتجات")
        .equals(
            "panel.language.translations.Delete selected (:count)",
            "حذف المحدد (:count)",
        );

    // Messages from Rust come in Arabic too.
    let page = app
        .get("/admin/catalog/categories")
        .acting_as(&admin)
        .with_cookies_from(&switched)
        .await;
    let id = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();
    let saved = app
        .put(format!("/admin/catalog/categories/{id}"))
        .acting_as(&admin)
        .with_cookies_from(&switched)
        .json(json!({ "name": "Keyboards", "slug": "keyboards", "is_visible": true }))
        .await;
    saved.assert_redirect();
    app.get("/admin/catalog/categories")
        .acting_as(&admin)
        .with_cookies_from(&saved)
        .await
        .assert_inertia()
        .flash("polypanel.message", "تم حفظ التصنيف.");

    // Languages the panel doesn't offer are ignored.
    let ignored = app
        .post("/admin/locale")
        .acting_as(&admin)
        .json(json!({ "locale": "xx" }))
        .await;
    app.get("/admin")
        .acting_as(&admin)
        .with_cookies_from(&ignored)
        .await
        .assert_inertia()
        .equals("panel.language.locale", "en");
}

#[laravel::test]
async fn the_panel_also_speaks_french_and_spanish(app: Application) {
    let admin = admin().await;
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("panel.language.locales.2.label", "Français")
        .equals("panel.language.locales.3.label", "Español");

    let french = app
        .post("/admin/locale")
        .acting_as(&admin)
        .json(json!({ "locale": "fr" }))
        .await;
    app.get("/admin/products")
        .acting_as(&admin)
        .with_cookies_from(&french)
        .await
        .assert_inertia()
        .equals("panel.language.locale", "fr")
        .equals("panel.language.direction", "ltr")
        // The app's label, then PolyPanel's own text.
        .equals("panel.language.translations.Products", "Produits")
        .equals("panel.language.translations.Sign out", "Se déconnecter");

    // Spanish has PolyPanel's text only: the demo's labels stay in English.
    let spanish = app
        .post("/admin/locale")
        .acting_as(&admin)
        .json(json!({ "locale": "es" }))
        .await;
    let page = app
        .get("/admin/catalog/categories")
        .acting_as(&admin)
        .with_cookies_from(&spanish)
        .await;
    page.assert_inertia()
        .equals("panel.language.locale", "es")
        .equals("panel.language.translations.Filters", "Filtros")
        .missing("panel.language.translations.Products");
    let id = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();
    let saved = app
        .put(format!("/admin/catalog/categories/{id}"))
        .acting_as(&admin)
        .with_cookies_from(&spanish)
        .json(json!({ "name": "Keyboards", "slug": "keyboards", "is_visible": true }))
        .await;
    app.get("/admin/catalog/categories")
        .acting_as(&admin)
        .with_cookies_from(&saved)
        .await
        .assert_inertia()
        .flash("polypanel.message", "Category guardado.");
}

#[laravel::test]
async fn hidden_fields_are_neither_required_nor_saved(app: Application) {
    let admin = admin().await;
    let product = |on_sale: bool, sale_price: serde_json::Value| {
        json!({
            "name": "Desk Lamp",
            "sku": "DL-001",
            "price": 30,
            "stock": 4,
            "status": "draft",
            "published_at": "2026-12-01",
            "variants": [{ "name": "Black", "on_sale": on_sale, "price": 30, "sale_price": sale_price, "sku": "DL-001-B" }],
        })
    };

    // A variant on sale shows its sale price, which is required.
    app.post("/admin/products")
        .acting_as(&admin)
        .from("/admin/products/create")
        .json(product(true, serde_json::Value::Null))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["variants.0.sale_price"]);

    // Off sale, the sale price is hidden: not required, and dropped. A draft has no publish date.
    app.post("/admin/products")
        .acting_as(&admin)
        .json(product(false, json!("12")))
        .await
        .assert_redirect_to("/admin/products");

    app.assert_database_has(
        "products",
        json!({
            "sku": "DL-001",
            "published_at": null,
            "variants": r#"[{"name":"Black","on_sale":false,"price":30,"sku":"DL-001-B"}]"#,
        }),
    )
    .await;
}

#[laravel::test]
async fn live_fields_run_their_hooks_and_return_the_changes(app: Application) {
    let admin = admin().await;
    let state = |resource: &str, body: serde_json::Value| {
        app.post(format!("/admin/{resource}/form-state"))
            .acting_as(&admin)
            .header("Accept", "application/json")
            .json(body)
    };

    // Leaving the name fills a blank slug, and leaves a typed one alone.
    let response = state(
        "catalog/categories",
        json!({ "field": "name", "data": { "name": "Gaming Chairs", "slug": "" } }),
    )
    .await;
    response.assert_ok();
    let body: serde_json::Value = response.json();
    assert_eq!(body["changes"], json!({ "slug": "gaming-chairs" }));

    let response = state(
        "catalog/categories",
        json!({ "field": "name", "data": { "name": "Gaming Chairs", "slug": "chairs" } }),
    )
    .await;
    let body: serde_json::Value = response.json();
    assert_eq!(body["changes"], json!({}));

    // Publishing a product without a date dates it today.
    let response = state(
        "products",
        json!({ "field": "status", "old": "draft", "data": { "status": "published", "published_at": null } }),
    )
    .await;
    let body: serde_json::Value = response.json();
    let today = laravel::now().strftime("%Y-%m-%d").to_string();
    assert_eq!(body["changes"], json!({ "published_at": today }));

    // Fields without a hook change nothing.
    let response = state("products", json!({ "field": "name", "data": { "name": "Lamp" } })).await;
    let body: serde_json::Value = response.json();
    assert_eq!(body["changes"], json!({}));

    // Editing needs a record the viewer may edit.
    state("products", json!({ "field": "status", "record": 999, "data": {} }))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn dependent_selects_only_accept_their_parents_options(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/customers?search=sara").acting_as(&admin).await;
    let id = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();

    // The form sends each city with its country.
    app.get(format!("/admin/customers/{id}/edit"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("form.fields.0.schema.1.schema.1.dependsOn", "country")
        .equals("form.fields.0.schema.1.schema.1.options.0.parent", "EG");

    let customer = |country: &str, city: &str| json!({ "name": "Sara Ali", "email": "sara@example.com", "country": country, "city": city, "is_active": true });

    // Riyadh is a real option, but not one of Egypt's.
    app.put(format!("/admin/customers/{id}"))
        .acting_as(&admin)
        .from(&format!("/admin/customers/{id}/edit"))
        .json(customer("EG", "riyadh"))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["city"]);

    app.put(format!("/admin/customers/{id}"))
        .acting_as(&admin)
        .json(customer("SA", "riyadh"))
        .await
        .assert_redirect_to("/admin/customers");

    app.assert_database_has(
        "customers",
        json!({ "name": "Sara Ali", "country": "SA", "city": "riyadh" }),
    )
    .await;
}

#[laravel::test]
async fn relation_managers_list_create_edit_and_delete_related_records(app: Application) {
    let admin = admin().await;
    let page = app
        .get("/admin/catalog/categories?search=keyboards")
        .acting_as(&admin)
        .await;
    let category = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();
    let page = app.get("/admin/catalog/categories?search=mice").acting_as(&admin).await;
    let other = page.assert_inertia().prop("records.data.0.id").cloned().unwrap();
    let url = format!("/admin/catalog/categories/{category}/relations/products");
    let edit = format!("/admin/catalog/categories/{category}/edit");

    // The edit and view pages describe the manager; only the edit page lets the viewer add records.
    app.get(&edit)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("relationManagers.0.name", "products")
        .equals("relationManagers.0.title", "Products")
        .equals("relationManagers.0.label", "Product")
        .equals("relationManagers.0.url", url.as_str())
        .equals("relationManagers.0.canCreate", true)
        .has_count("relationManagers.0.table.columns", 4)
        .has_count("relationManagers.0.form.fields", 6);
    app.get(format!("/admin/catalog/categories/{category}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("relationManagers.0.canCreate", false);

    // Only the category's own products, searched and sorted like a list page.
    let list = |query: &str| {
        app.get(format!("{url}{query}"))
            .acting_as(&admin)
            .header("Accept", "application/json")
    };
    let body: serde_json::Value = list("").await.json();
    assert_eq!(body["records"]["total"], 2);
    assert_eq!(body["records"]["data"][0]["name"], "Ergonomic Keyboard");
    assert_eq!(body["records"]["data"][0]["_can"]["edit"], true);
    let body: serde_json::Value = list("?search=mech").await.json();
    assert_eq!(body["records"]["total"], 1);
    let body: serde_json::Value = list("?filters[status]=archived").await.json();
    assert_eq!(body["records"]["data"][0]["sku"], "KB-004");

    // Creating validates, then points the new product at the category.
    app.post(&url)
        .acting_as(&admin)
        .from(&edit)
        .json(json!({ "name": "", "sku": "KB-001", "price": 10, "stock": 1, "status": "draft" }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["name", "sku"]);
    app.post(&url)
        .acting_as(&admin)
        .from(&edit)
        .json(json!({ "name": "Compact Keyboard", "sku": "KB-006", "price": 59, "stock": 5, "status": "published", "category_id": other }))
        .await
        .assert_redirect_to(&edit);
    app.assert_database_has(
        "products",
        json!({ "sku": "KB-006", "category_id": category, "stock": 5 }),
    )
    .await;
    let body: serde_json::Value = list("?search=compact").await.json();
    let product = body["records"]["data"][0]["id"].clone();

    // Editing loads the form's values and saves the changes.
    let body: serde_json::Value = list(&format!("/{product}")).await.json();
    assert_eq!(body["record"]["sku"], "KB-006");
    assert_eq!(body["record"]["is_featured"], false);
    app.put(format!("{url}/{product}"))
        .acting_as(&admin)
        .from(&edit)
        .json(json!({ "name": "Compact Keyboard", "sku": "KB-006", "price": 64, "stock": 3, "status": "published" }))
        .await
        .assert_redirect_to(&edit);
    app.assert_database_has("products", json!({ "sku": "KB-006", "price": 64, "stock": 3 }))
        .await;

    // Another category's products are out of reach.
    let body: serde_json::Value = app
        .get(format!("/admin/catalog/categories/{other}/relations/products"))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await
        .json();
    let mouse = body["records"]["data"][0]["id"].clone();
    app.delete(format!("{url}/{mouse}"))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get(format!("/admin/catalog/categories/{category}/relations/nothing"))
        .acting_as(&admin)
        .await
        .assert_not_found();

    // Deleting removes the product.
    app.delete(format!("{url}/{product}"))
        .acting_as(&admin)
        .from(&edit)
        .await
        .assert_redirect_to(&edit);
    app.assert_database_missing("products", json!({ "sku": "KB-006" }))
        .await;
}

#[laravel::test]
async fn plugins_bring_render_hooks_and_custom_fields(app: Application) {
    let admin = admin().await;

    // The store tools plugin's top bar badge shows everywhere, its announcement on the dashboard.
    let page = app.get("/admin").acting_as(&admin).await;
    let hooks = page.assert_inertia().prop("panel.hooks").cloned().unwrap();
    assert_eq!(hooks["topbar.end"][0]["component"], "store-status");
    assert_eq!(hooks["content.start"][0]["component"], "announcement");
    assert_eq!(
        hooks["content.start"][0]["props"]["message"],
        "Free shipping on every order this week."
    );
    let page = app.get("/admin/products").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let hooks = inertia.prop("panel.hooks").cloned().unwrap();
    assert_eq!(hooks["topbar.end"][0]["component"], "store-status");
    assert!(hooks.get("content.start").is_none());

    // Its star rating renders through the registered component, in the table and the form.
    let columns = inertia.prop("table.columns").cloned().unwrap();
    let rating = columns
        .as_array()
        .unwrap()
        .iter()
        .find(|column| column["name"] == "rating")
        .unwrap();
    assert_eq!(
        rating["format"],
        json!({ "type": "custom", "component": "star-rating" })
    );
    assert_eq!(rating["props"], json!({ "max": 5 }));

    let page = app.get("/admin/products/create").acting_as(&admin).await;
    let fields = page.assert_inertia().prop("form.fields.0.schema").cloned().unwrap();
    let field = fields
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["name"] == "rating")
        .unwrap();
    assert_eq!(field["kind"], "custom");
    assert_eq!(field["component"], "star-rating");

    // The value is validated by the field's rules, and saved as a number.
    let product = json!({ "name": "Desk Lamp", "sku": "LP-010", "price": 30, "stock": 2, "status": "draft", "channels": ["web"] });
    let mut invalid = product.clone();
    invalid["rating"] = json!(9);
    app.post("/admin/products")
        .acting_as(&admin)
        .from("/admin/products/create")
        .json(invalid)
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["rating"]);
    let mut valid = product;
    valid["rating"] = json!(4);
    app.post("/admin/products")
        .acting_as(&admin)
        .json(valid)
        .await
        .assert_redirect_to("/admin/products");
    app.assert_database_has("products", json!({ "sku": "LP-010", "rating": 4 }))
        .await;
}

/// A one-pixel PNG.
const PNG: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0xd, 0xa, 0x1a, 0xa, 0x0, 0x0, 0x0, 0xd, 0x49, 0x48, 0x44, 0x52, 0x0, 0x0, 0x0, 0x1, 0x0,
    0x0, 0x0, 0x1, 0x8, 0x2, 0x0, 0x0, 0x0, 0x90, 0x77, 0x53, 0xde, 0x0, 0x0, 0x0, 0xc, 0x49, 0x44, 0x41, 0x54, 0x78,
    0x9c, 0x63, 0x50, 0x4d, 0x7e, 0xd, 0x0, 0x2, 0x24, 0x1, 0x74, 0x9a, 0x1a, 0x41, 0xd4, 0x0, 0x0, 0x0, 0x0, 0x49,
    0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[laravel::test]
async fn file_uploads_store_files_and_save_only_their_own_paths(app: Application) {
    use laravel::http::client::Attachment;

    let disk = laravel::storage::fake("public").unwrap();
    let admin = admin().await;
    let upload = |name: &'static str, bytes: Vec<u8>| {
        app.post("/admin/products/upload")
            .acting_as(&admin)
            .header("Accept", "application/json")
            .attach("file", Attachment::from_data(bytes, name))
            .form([("field", "image"), ("record", "1")])
    };

    // The field takes images only.
    let refused = upload("notes.txt", b"hello".to_vec()).await;
    refused.assert_status(422);
    assert_eq!(
        refused.json()["errors"]["file"][0],
        "The Image must be a file of type: image/*."
    );

    let first = upload("mug.png", PNG.to_vec()).await;
    first.assert_ok();
    let body = first.json();
    let path = body["path"].as_str().unwrap().to_owned();
    assert!(path.starts_with("products/"), "{path}");
    assert_eq!(body["name"], "mug.png");
    assert!(body["url"].as_str().unwrap().ends_with(&path));
    disk.assert_exists(&path).await;

    let mut record = app
        .get("/admin/products/1/edit")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .prop("record")
        .cloned()
        .unwrap();
    record["channels"] = json!(["web"]);

    // A path this session didn't upload is refused.
    record["image"] = json!("products/someone-else.png");
    app.put("/admin/products/1")
        .acting_as(&admin)
        .from("/admin/products/1/edit")
        .json(&record)
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["image"]);

    record["image"] = json!(path);
    app.put("/admin/products/1")
        .acting_as(&admin)
        .with_cookies_from(&first)
        .json(&record)
        .await
        .assert_redirect_to("/admin/products");
    app.assert_database_has("products", json!({ "id": 1, "image": path }))
        .await;

    // Records carry their files' URLs.
    let list = app.get("/admin/products").acting_as(&admin).await;
    let rows = list.assert_inertia().prop("records.data").cloned().unwrap();
    let row = rows.as_array().unwrap().iter().find(|row| row["id"] == 1).unwrap();
    assert!(row["_files"][&path].as_str().unwrap().ends_with(&path));
    let edit = app.get("/admin/products/1/edit").acting_as(&admin).await;
    let files = edit.assert_inertia().prop("record._files").cloned().unwrap();
    assert!(files.get(&path).is_some());

    // Replacing the image deletes the old file.
    let second = upload("mug-2.png", PNG.to_vec()).await;
    let replacement = second.json()["path"].as_str().unwrap().to_owned();
    record["image"] = json!(replacement);
    app.put("/admin/products/1")
        .acting_as(&admin)
        .with_cookies_from(&second)
        .json(&record)
        .await
        .assert_redirect_to("/admin/products");
    disk.assert_missing(&path).await;
    disk.assert_exists(&replacement).await;
}

#[laravel::test]
async fn relationship_selects_create_options_in_a_modal(app: Application) {
    let admin = admin().await;
    app.get("/admin/products/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("form.fields.0.schema.2.createOptionForm.fields.1.name", "slug");

    let taken = app
        .post("/admin/products/options/category_id")
        .acting_as(&admin)
        .json(json!({ "name": "Webcams", "slug": "mice" }))
        .await;
    taken.assert_status(422);
    assert!(taken.json()["errors"]["slug"].is_array());

    let created = app
        .post("/admin/products/options/category_id")
        .acting_as(&admin)
        .json(json!({ "name": "Webcams", "slug": "webcams" }))
        .await;
    created.assert_ok();
    let option = created.json()["option"].clone();
    assert_eq!(option["label"], "Webcams");
    app.assert_database_has("categories", json!({ "name": "Webcams", "slug": "webcams" }))
        .await;
    let row = laravel::db::table("categories")
        .filter(laravel::db::col("slug").eq("webcams"))
        .first::<polypanel::record::Record>()
        .await
        .unwrap()
        .unwrap()
        .0;
    assert_eq!(row["id"].to_string(), option["value"].as_str().unwrap());
    assert!(!row["created_at"].is_null(), "the categories resource keeps timestamps");

    // Only a select with a create option form creates rows.
    app.post("/admin/products/options/status")
        .acting_as(&admin)
        .json(json!({ "name": "x" }))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn many_to_many_selects_save_through_the_pivot_table(app: Application) {
    let admin = admin().await;
    let collection = |slug: &'static str| async move {
        laravel::db::table("collections")
            .filter(laravel::db::col("slug").eq(slug))
            .value::<i64>("id")
            .await
            .unwrap()
            .unwrap()
    };
    let best = collection("best-sellers").await;
    let gaming = collection("gaming-gear").await;
    let clearance = collection("clearance").await;

    // The edit page loads the product's collections from the pivot table.
    let edit = app.get("/admin/products/1/edit").acting_as(&admin).await;
    let inertia = edit.assert_inertia();
    let mut record = inertia.prop("record").cloned().unwrap();
    let mut chosen: Vec<i64> = record["collections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_i64().unwrap())
        .collect();
    chosen.sort_unstable();
    assert_eq!(chosen, [best, gaming]);
    let fields = inertia.prop("form.fields.0.schema").cloned().unwrap();
    let field = fields
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["name"] == "collections")
        .unwrap();
    assert_eq!(field["multiple"], true);
    assert_eq!(
        field["options"].as_array().unwrap().len(),
        3,
        "a preloaded select sends its options"
    );

    // Unknown keys are refused item by item.
    record["channels"] = json!(["web"]);
    record["collections"] = json!([best, 999_999]);
    app.put("/admin/products/1")
        .acting_as(&admin)
        .from("/admin/products/1/edit")
        .json(&record)
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["collections.1"]);

    // Saving replaces the pivot rows.
    record["collections"] = json!([clearance]);
    app.put("/admin/products/1")
        .acting_as(&admin)
        .json(&record)
        .await
        .assert_redirect_to("/admin/products");
    app.assert_database_has(
        "collection_product",
        json!({ "product_id": 1, "collection_id": clearance }),
    )
    .await;
    app.assert_database_missing("collection_product", json!({ "product_id": 1, "collection_id": best }))
        .await;

    // The other side of the relationship sees the change.
    let listed = app
        .get(format!("/admin/catalog/collections/{clearance}/relations/products"))
        .acting_as(&admin)
        .await
        .json();
    assert_eq!(listed["records"]["total"], 2);
    assert_eq!(listed["records"]["data"][0]["_can"]["detach"], true);
}

#[laravel::test]
async fn many_to_many_relation_managers_attach_and_detach(app: Application) {
    let admin = admin().await;
    app.post("/admin/catalog/collections")
        .acting_as(&admin)
        .json(json!({ "name": "New in", "slug": "new-in" }))
        .await
        .assert_redirect_to("/admin/catalog/collections");
    let new_in = laravel::db::table("collections")
        .filter(laravel::db::col("slug").eq("new-in"))
        .value::<i64>("id")
        .await
        .unwrap()
        .unwrap();
    let url = format!("/admin/catalog/collections/{new_in}/relations/products");

    let page = app
        .get(format!("/admin/catalog/collections/{new_in}/edit"))
        .acting_as(&admin)
        .await;
    page.assert_inertia()
        .equals("relationManagers.0.pivot", true)
        .equals("relationManagers.0.canAttach", true);
    let empty = app.get(&url).acting_as(&admin).await.json();
    assert_eq!(empty["records"]["total"], 0);

    // Every product can be attached at first; searching narrows them.
    let all = app.get(format!("{url}/attachable")).acting_as(&admin).await.json();
    assert_eq!(all["options"].as_array().unwrap().len(), 5);
    let mice = app
        .get(format!("{url}/attachable?search=mouse"))
        .acting_as(&admin)
        .await
        .json();
    assert_eq!(mice["options"].as_array().unwrap().len(), 2);

    app.post(format!("{url}/attach"))
        .acting_as(&admin)
        .json(json!({ "records": [1, "2"] }))
        .await
        .assert_redirect();
    app.assert_database_has(
        "collection_product",
        json!({ "collection_id": new_in, "product_id": 2 }),
    )
    .await;
    // Attaching again adds no second row.
    app.post(format!("{url}/attach"))
        .acting_as(&admin)
        .json(json!({ "records": [1] }))
        .await
        .assert_redirect();
    assert_eq!(app.get(&url).acting_as(&admin).await.json()["records"]["total"], 2);
    let rest = app.get(format!("{url}/attachable")).acting_as(&admin).await.json();
    assert_eq!(rest["options"].as_array().unwrap().len(), 3);
    app.post(format!("{url}/attach"))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({ "records": [] }))
        .await
        .assert_status(422);

    // Detaching unlinks the product and keeps it.
    app.post(format!("{url}/detach"))
        .acting_as(&admin)
        .json(json!({ "records": [2] }))
        .await
        .assert_redirect();
    app.assert_database_missing(
        "collection_product",
        json!({ "collection_id": new_in, "product_id": 2 }),
    )
    .await;
    app.assert_database_has("products", json!({ "id": 2 })).await;
    // A product outside the collection can't be detached from it.
    app.post(format!("{url}/detach"))
        .acting_as(&admin)
        .json(json!({ "records": [3] }))
        .await
        .assert_not_found();

    // A product created here joins the collection.
    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "name": "Webcam", "sku": "WC-1", "price": 59, "stock": 3, "status": "draft" }))
        .await
        .assert_redirect();
    let webcam = laravel::db::table("products")
        .filter(laravel::db::col("sku").eq("WC-1"))
        .value::<i64>("id")
        .await
        .unwrap()
        .unwrap();
    app.assert_database_has(
        "collection_product",
        json!({ "collection_id": new_in, "product_id": webcam }),
    )
    .await;

    // A has-many relation manager has no pivot to attach through (unless it associates).
    app.get("/admin/customers/1/relations/notes/attachable")
        .acting_as(&admin)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn has_one_layouts_save_to_the_related_row(app: Application) {
    let admin = admin().await;
    let product_id = |sku: &'static str| async move {
        let product: i64 = laravel::db::table("products")
            .filter(laravel::db::col("sku").eq(sku))
            .value("id")
            .await
            .unwrap()
            .unwrap();
        product
    };

    // The edit page loads the related row's values with the record's own.
    let edit = app.get("/admin/products/1/edit").acting_as(&admin).await;
    let mut record = edit.assert_inertia().prop("record").cloned().unwrap();
    assert_eq!(record["url_handle"], "mechanical-keyboard");
    assert_eq!(
        record["meta_title"],
        "Mechanical Keyboard: tactile switches, quiet build"
    );

    // The view page shows them too.
    let view = app.get("/admin/products/1").acting_as(&admin).await;
    assert_eq!(
        view.assert_inertia().prop("record.url_handle").cloned().unwrap(),
        "mechanical-keyboard"
    );

    // Saving updates the related row, not the product's columns.
    record["channels"] = json!(["web"]);
    record["meta_title"] = json!("Mechanical keyboard");
    app.put("/admin/products/1")
        .acting_as(&admin)
        .json(&record)
        .await
        .assert_redirect_to("/admin/products");
    app.assert_database_has(
        "product_seo",
        json!({ "product_id": 1, "url_handle": "mechanical-keyboard", "meta_title": "Mechanical keyboard" }),
    )
    .await;

    // A product without a related row gets one, and a handle another product uses is refused.
    app.post("/admin/products")
        .acting_as(&admin)
        .from("/admin/products/create")
        .json(json!({
            "name": "Trackball", "sku": "TB-1", "price": 1, "stock": 1, "status": "draft",
            "url_handle": "mechanical-keyboard",
        }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["url_handle"]);
    app.post("/admin/products")
        .acting_as(&admin)
        .json(json!({
            "name": "Trackball", "sku": "TB-1", "price": 1, "stock": 1, "status": "draft",
            "url_handle": "trackball", "meta_title": "Trackball",
        }))
        .await
        .assert_redirect_to("/admin/products");
    let trackball = product_id("TB-1").await;
    app.assert_database_has(
        "product_seo",
        json!({ "product_id": trackball, "url_handle": "trackball", "meta_title": "Trackball" }),
    )
    .await;

    // Deleting the product deletes its related row.
    app.delete(format!("/admin/products/{trackball}"))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/products");
    app.assert_database_missing("product_seo", json!({ "product_id": trackball }))
        .await;
}
