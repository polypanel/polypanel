use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::record::Record;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

/// What Inertia's client sends with each visit, so validation errors redirect back.
const INERTIA_ACCEPT: &str = "text/html, application/xhtml+xml";

async fn row(table: &str, column: &str, value: &str) -> serde_json::Map<String, serde_json::Value> {
    laravel::db::table(table.to_owned())
        .filter(col(column).eq(value.to_owned()))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("no {table} row with {column} {value}"))
        .0
}

async fn coupon_id(code: &str) -> i64 {
    row("coupons", "code", code).await["id"].as_i64().unwrap()
}

#[laravel::test]
async fn simple_resources_create_and_edit_in_modals_on_the_list(app: Application) {
    let admin = admin().await;
    app.get("/admin/coupons")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("PolyPanel/ListRecords")
        .equals("resource.simple", true)
        .equals("createForm.form.fields.0.name", "code")
        .equals("createForm.record.code", serde_json::Value::Null)
        .equals("records.data.0.code", "SUMMER15");

    // The create and edit pages lead to the list, with their modal open.
    app.get("/admin/coupons/create")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/coupons?create=1");
    let winter = coupon_id("WINTER25").await;
    app.get(format!("/admin/coupons/{winter}/edit"))
        .acting_as(&admin)
        .await
        .assert_redirect_to(format!("/admin/coupons?edit={winter}"));

    // The edit modal fetches its form and the record's values.
    let form = app
        .get(format!("/admin/coupons/{winter}/form"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .json();
    assert_eq!(form["form"]["fields"][0]["name"], "code");
    assert_eq!(form["record"]["code"], "WINTER25");
    assert_eq!(form["record"]["discount"], 25);
    assert_eq!(form["record"]["is_active"], true);
    assert_eq!(form["recordTitle"], "WINTER25");
    assert_eq!(form["recordUrl"], format!("/admin/coupons/{winter}"));
    app.get("/admin/coupons/999/form")
        .acting_as(&admin)
        .await
        .assert_not_found();

    // Saving from a modal goes back to the list as it was, search and all.
    app.post("/admin/coupons")
        .acting_as(&admin)
        .from("/admin/coupons?search=W")
        .header("X-PolyPanel-Modal", "1")
        .json(json!({ "code": "SPRING20", "discount": 20, "expires_on": "", "is_active": true }))
        .await
        .assert_redirect_to("/admin/coupons?search=W");
    app.assert_database_has("coupons", json!({ "code": "SPRING20", "discount": 20 }))
        .await;

    app.put(format!("/admin/coupons/{winter}"))
        .acting_as(&admin)
        .from("/admin/coupons?sort=discount")
        .header("X-PolyPanel-Modal", "1")
        .json(json!({ "code": "WINTER30", "discount": 30, "expires_on": "2026-12-31", "is_active": true }))
        .await
        .assert_redirect_to("/admin/coupons?sort=discount");
    app.assert_database_has("coupons", json!({ "id": winter, "code": "WINTER30", "discount": 30 }))
        .await;

    // Errors come back to the modal.
    app.post("/admin/coupons")
        .acting_as(&admin)
        .from("/admin/coupons")
        .json(json!({ "code": "WINTER30", "discount": 0 }))
        .header("X-PolyPanel-Modal", "1")
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["code", "discount"]);

    // Other resources keep their pages.
    let products = app.get("/admin/products").acting_as(&admin).await;
    products
        .assert_inertia()
        .equals("resource.simple", false)
        .equals("createForm", serde_json::Value::Null);
    app.get("/admin/products/create")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("PolyPanel/CreateRecord");
}

#[laravel::test]
async fn replicating_copies_a_record_with_its_files_and_relations(app: Application) {
    let disk = laravel::storage::fake("public").unwrap();
    let admin = admin().await;
    laravel::storage::disk("public")
        .unwrap()
        .put("products/keyboard.png", b"png".to_vec())
        .await
        .unwrap();
    laravel::db::table("products")
        .filter(col("sku").eq("KB-001"))
        .update(laravel::db::Values::new().set("image", "products/keyboard.png"))
        .await
        .unwrap();
    let original = row("products", "sku", "KB-001").await;
    let id = original["id"].clone();

    app.get("/admin/products")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("table.actions.3.name", "replicate")
        .equals("table.actions.3.replicate", true)
        .equals("table.actions.3.label", "Replicate")
        .equals("table.headerActions.0.keyBindings", json!(["mod+shift+a"]));

    // A unique column needs a new value.
    app.post("/admin/products/actions/record/replicate")
        .acting_as(&admin)
        .from("/admin/products")
        .json(json!({ "_record": id, "name": "Mechanical Keyboard TKL", "sku": "KB-001" }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["sku"]);

    let response = app
        .post("/admin/products/actions/record/replicate")
        .acting_as(&admin)
        .from("/admin/products")
        .json(json!({ "_record": id, "name": "Mechanical Keyboard TKL", "sku": "KB-011" }))
        .await;
    let copy = row("products", "sku", "KB-011").await;
    let copy_id = copy["id"].as_i64().unwrap();
    // On to the copy's edit page.
    response.assert_redirect_to(format!("/admin/products/{copy_id}/edit"));

    assert_ne!(copy["id"], original["id"]);
    assert_eq!(copy["name"], "Mechanical Keyboard TKL");
    assert_eq!(copy["price"], original["price"]);
    assert_eq!(copy["category_id"], original["category_id"]);
    assert_eq!(copy["description"], original["description"]);
    // What `mutate_replica` and `excluding` changed.
    assert_eq!(copy["status"], "draft");
    assert_eq!(copy["is_featured"], 0);
    assert_eq!(copy["published_at"], serde_json::Value::Null);
    assert_ne!(copy["created_at"], serde_json::Value::Null);

    // The copy has its own file, and the original keeps its own.
    let image = copy["image"].as_str().unwrap().to_owned();
    assert!(image.starts_with("products/") && image.ends_with(".png"), "{image}");
    assert_ne!(image, "products/keyboard.png");
    disk.assert_exists(&image).await;
    disk.assert_exists("products/keyboard.png").await;

    // Its collections, and its SEO record without the unique handle.
    let collections = laravel::db::table("collection_product")
        .filter(col("product_id").eq(copy_id))
        .count()
        .await
        .unwrap();
    assert_eq!(collections, 2);
    let seo = row("product_seo", "product_id", &copy_id.to_string()).await;
    assert_eq!(seo["meta_title"], "Mechanical Keyboard: tactile switches, quiet build");
    assert_eq!(seo["url_handle"], serde_json::Value::Null);

    // A product without an SEO record gives a copy without one.
    let mouse = row("products", "sku", "MS-002").await["id"].clone();
    app.post("/admin/products/actions/record/replicate")
        .acting_as(&admin)
        .json(json!({ "_record": mouse, "name": "Wireless Mouse 2", "sku": "MS-012" }))
        .await
        .assert_redirect();
    let mouse_copy = row("products", "sku", "MS-012").await["id"].as_i64().unwrap();
    app.assert_database_missing("product_seo", json!({ "product_id": mouse_copy }))
        .await;
}

#[laravel::test]
async fn replicating_a_simple_resource_opens_the_copy_in_its_modal(app: Application) {
    let admin = admin().await;
    let welcome = coupon_id("WELCOME10").await;
    app.post("/admin/coupons/actions/record/replicate")
        .acting_as(&admin)
        .json(json!({ "_record": welcome, "code": "WELCOME15" }))
        .await
        .assert_redirect();
    let copy = row("coupons", "code", "WELCOME15").await;
    assert_eq!(copy["discount"], 10);
    // The copy starts inactive.
    assert_eq!(copy["is_active"], 0);
    let copy_id = copy["id"].as_i64().unwrap();
    app.get(format!("/admin/coupons/{copy_id}/edit"))
        .acting_as(&admin)
        .await
        .assert_redirect_to(format!("/admin/coupons?edit={copy_id}"));

    // Copying needs permission to create.
    let shopper = create!(User::factory() { email: "shopper@shop.test" }).await.unwrap();
    app.post("/admin/coupons/actions/record/replicate")
        .acting_as(&shopper)
        .json(json!({ "_record": welcome, "code": "WELCOME20" }))
        .await
        .assert_forbidden();
    app.assert_database_missing("coupons", json!({ "code": "WELCOME20" }))
        .await;
}
