//! Callouts, text, HTML, images, empty states, flex rows, code entries, embedded relation tables,
//! and tabs kept in the address.

use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

/// Every component in `fields`, inside layouts too, in order.
fn flatten(fields: &Value) -> Vec<Value> {
    let mut all = Vec::new();
    for field in fields.as_array().into_iter().flatten() {
        all.push(field.clone());
        all.extend(flatten(&field["schema"]));
    }
    all
}

fn find(fields: &[Value], kind: &str) -> Vec<Value> {
    fields.iter().filter(|field| field["kind"] == kind).cloned().collect()
}

async fn product_id(sku: &str) -> i64 {
    laravel::db::table("products")
        .filter(col("sku").eq(sku))
        .value("id")
        .await
        .unwrap()
        .unwrap()
}

#[laravel::test]
async fn a_view_page_shows_components_beside_its_entries(app: Application) {
    let admin = admin().await;
    let id = product_id("KB-001").await;
    let page = app.get(format!("/admin/products/{id}")).acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let fields = flatten(inertia.prop("infolist.fields").unwrap());

    // The details tabs keep the open one in the address.
    let tabs = find(&fields, "tabs");
    assert_eq!(tabs[0]["props"]["persistTab"], "tab");

    let callout = &find(&fields, "callout")[0];
    assert_eq!(callout["label"], "Staff only");
    assert_eq!(callout["description"], "Customers never see these notes.");
    assert_eq!(callout["props"]["color"], "warning");
    assert_eq!(callout["icon"], "eye-slash");

    let empty = &find(&fields, "empty_state")[0];
    assert_eq!(empty["label"], "No reviews yet");

    // A flex row of an image, HTML, and text.
    let flex = &find(&fields, "flex")[0];
    let kinds: Vec<&str> = flex["schema"]
        .as_array()
        .unwrap()
        .iter()
        .map(|child| child["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["image", "html", "text_block"]);
    let image = &flex["schema"][0];
    assert_eq!(image["props"]["src"], "/images/logo.svg");
    assert_eq!(image["props"]["alt"], "PolyPanel Store");
    assert_eq!(image["props"]["height"], 64);
    assert_eq!(flex["schema"][2]["props"]["color"], "gray");

    // The HTML keeps its formatting and link, and loses its script.
    let html = flex["schema"][1]["content"].as_str().unwrap();
    assert!(html.contains("<strong>PolyPanel Store</strong>"), "{html}");
    assert!(html.contains("href=\"https://example.com/support\""), "{html}");
    assert!(!html.contains("script") && !html.contains("alert"), "{html}");

    // The code entry reads the attributes column.
    let code = find(&fields, "entry")
        .into_iter()
        .find(|entry| entry["entry"]["format"]["type"] == "code")
        .unwrap();
    assert_eq!(code["name"], "attributes");
    assert_eq!(code["entry"]["format"]["language"], "json");
    assert_eq!(inertia.prop("record.attributes.switches").unwrap(), "Brown");
}

#[laravel::test]
async fn components_show_in_forms_and_are_never_saved(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/products/create").acting_as(&admin).await;
    let fields = flatten(page.assert_inertia().prop("form.fields").unwrap());
    let callout = &find(&fields, "callout")[0];
    assert_eq!(callout["label"], "Prices include tax");
    assert_eq!(callout["props"]["color"], "info");
    let name = callout["name"].as_str().unwrap().to_owned();

    // A value sent under a component's name goes nowhere, and doesn't stop the save.
    app.post("/admin/products")
        .acting_as(&admin)
        .json(json!({
            "name": "Desk Mat",
            "sku": "DM-010",
            "price": "19.90",
            "stock": 4,
            "status": "draft",
            name: "<script>alert(1)</script>",
        }))
        .await
        .assert_redirect();
    assert_eq!(
        laravel::db::table("products")
            .filter(col("sku").eq("DM-010"))
            .count()
            .await
            .unwrap(),
        1
    );
}

#[laravel::test]
async fn a_view_page_embeds_a_relation_table_in_its_infolist(app: Application) {
    let admin = admin().await;
    let id: i64 = laravel::db::table("categories")
        .filter(col("slug").eq("keyboards"))
        .value("id")
        .await
        .unwrap()
        .unwrap();
    let page = app
        .get(format!("/admin/catalog/categories/{id}"))
        .acting_as(&admin)
        .await;
    let inertia = page.assert_inertia();
    let fields = flatten(inertia.prop("infolist.fields").unwrap());

    let tabs = &find(&fields, "tabs")[0];
    assert_eq!(tabs["props"]["persistTab"], "tab");
    let names: Vec<&str> = tabs["schema"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tab| tab["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["details", "products"]);

    // The products tab holds the products relation manager's table, which the page still sends.
    let table = &find(&fields, "relation_table")[0];
    assert_eq!(table["name"], "products");
    let managers = inertia.prop("relationManagers").unwrap().as_array().unwrap().clone();
    assert!(managers.iter().any(|manager| manager["name"] == "products"));
}
