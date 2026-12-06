//! The slider, toggle buttons, code editor, one-time code, morph-to select, and table select
//! fields: a coupon's offer details, saved from its modal.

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

async fn id_of(table: &str, column: &str, value: &str) -> i64 {
    laravel::db::table(table.to_owned())
        .filter(col(column).eq(value.to_owned()))
        .value("id")
        .await
        .unwrap()
        .unwrap()
}

async fn coupon(code: &str) -> serde_json::Map<String, serde_json::Value> {
    laravel::db::table("coupons")
        .filter(col("code").eq(code.to_owned()))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0
}

fn field<'a>(fields: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    fields
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["name"] == name)
        .unwrap_or_else(|| panic!("no field {name}"))
}

#[laravel::test]
async fn the_form_describes_each_new_field(app: Application) {
    let admin = admin().await;
    let winter = id_of("coupons", "code", "WINTER25").await;
    let form = app
        .get(format!("/admin/coupons/{winter}/form"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .json();
    let fields = &form["form"]["fields"];

    let discount = field(fields, "discount");
    assert_eq!(discount["kind"], "slider");
    assert_eq!(discount["min"], 5.0);
    assert_eq!(discount["max"], 100.0);
    assert_eq!(discount["step"], 5.0);

    let channel = field(fields, "channel");
    assert_eq!(channel["kind"], "toggle_buttons");
    assert_eq!(channel["optionIcons"]["in_store"], "shopping-bag");
    assert_eq!(channel["optionColors"]["both"], "success");
    assert_eq!(field(fields, "days")["multiple"], true);

    let pin = field(fields, "pin");
    assert_eq!(pin["kind"], "one_time_code");
    assert_eq!(pin["length"], 4);
    assert_eq!(pin["autocomplete"], "one-time-code");

    assert_eq!(field(fields, "conditions")["kind"], "code_editor");
    assert_eq!(field(fields, "conditions")["language"], "json");

    // Each table of a morph-to select comes with its rows, in a repeater too.
    let target = field(fields, "target");
    assert_eq!(target["kind"], "morph_to_select");
    assert_eq!(target["morphTypes"][0]["value"], "products");
    assert_eq!(target["morphTypes"][0]["label"], "Product");
    assert_eq!(target["morphTypes"][1]["label"], "Category");
    assert_eq!(target["morphTypes"][0]["options"].as_array().unwrap().len(), 5);
    assert_eq!(target["morphTypes"][1]["options"][0]["label"], "Keyboards");
    let item = field(&field(fields, "bundle")["schema"], "item");
    assert_eq!(item["morphTypes"][1]["value"], "collections");
    assert_eq!(item["morphTypes"][1]["options"].as_array().unwrap().len(), 3);

    // A table select searches the server, and names its columns.
    let gift = field(fields, "gift_product_id");
    assert_eq!(gift["kind"], "select");
    assert_eq!(gift["remote"], true);
    assert_eq!(gift["tableColumns"][0]["name"], "sku");
    assert_eq!(gift["tableColumns"][1]["label"], "Price");

    // An empty coupon starts with the defaults.
    assert_eq!(form["record"]["target"], serde_json::Value::Null);
    assert_eq!(form["record"]["days"], json!([]));
}

#[laravel::test]
async fn each_field_saves_and_loads_back(app: Application) {
    let admin = admin().await;
    let mouse = id_of("products", "sku", "MS-002").await;
    let gaming = id_of("products", "sku", "MS-005").await;
    let keyboards = id_of("categories", "slug", "keyboards").await;
    let best = id_of("collections", "slug", "best-sellers").await;

    app.post("/admin/coupons")
        .acting_as(&admin)
        .from("/admin/coupons")
        .header("X-PolyPanel-Modal", "1")
        .json(json!({
            "code": "BUNDLE40",
            "discount": 40,
            "is_active": true,
            "channel": "both",
            "days": ["fri", "sat"],
            "pin": "4821",
            "target": { "type": "categories", "id": keyboards },
            "gift_product_id": gaming,
            "conditions": "{\"min_total\": 100}",
            "bundle": [
                { "item": { "type": "products", "id": mouse }, "quantity": 2 },
                { "item": { "type": "collections", "id": best.to_string() }, "quantity": 1 },
            ],
        }))
        .await
        .assert_redirect_to("/admin/coupons");

    let saved = coupon("BUNDLE40").await;
    assert_eq!(saved["discount"], 40);
    assert_eq!(saved["channel"], "both");
    assert_eq!(saved["pin"], "4821");
    assert_eq!(saved["target_type"], "categories");
    assert_eq!(saved["target_id"], keyboards);
    assert_eq!(saved["gift_product_id"], gaming);
    assert_eq!(saved["conditions"], "{\"min_total\": 100}");
    let days: serde_json::Value = serde_json::from_str(saved["days"].as_str().unwrap()).unwrap();
    assert_eq!(days, json!(["fri", "sat"]));
    let bundle: serde_json::Value = serde_json::from_str(saved["bundle"].as_str().unwrap()).unwrap();
    assert_eq!(bundle[0]["item"], json!({ "type": "products", "id": mouse }));

    // The edit modal gets the values back as the fields hold them.
    let id = saved["id"].as_i64().unwrap();
    let form = app
        .get(format!("/admin/coupons/{id}/form"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .json();
    assert_eq!(
        form["record"]["target"],
        json!({ "type": "categories", "id": keyboards })
    );
    assert_eq!(form["record"]["days"], json!(["fri", "sat"]));
    assert_eq!(form["record"]["bundle"][1]["quantity"], 1);

    // Clearing the morph-to select empties both columns; a hidden PIN isn't saved.
    app.put(format!("/admin/coupons/{id}"))
        .acting_as(&admin)
        .from("/admin/coupons")
        .header("X-PolyPanel-Modal", "1")
        .json(json!({ "code": "BUNDLE40", "discount": 40, "is_active": true, "channel": "online", "pin": "4821", "target": null }))
        .await
        .assert_redirect_to("/admin/coupons");
    let saved = coupon("BUNDLE40").await;
    assert_eq!(saved["target_type"], serde_json::Value::Null);
    assert_eq!(saved["target_id"], serde_json::Value::Null);
    assert_eq!(saved["pin"], "4821");
}

#[laravel::test]
async fn each_field_validates_what_it_takes(app: Application) {
    let admin = admin().await;
    let post = |body: serde_json::Value| {
        app.post("/admin/coupons")
            .acting_as(&admin)
            .from("/admin/coupons")
            .json(body)
            .header("X-PolyPanel-Modal", "1")
            .header("X-Inertia", "true")
            .header("Accept", INERTIA_ACCEPT)
    };

    post(json!({
        "code": "BAD1",
        "discount": 150,
        "channel": "fax",
        "days": ["mon", "someday"],
        "conditions": "{not json",
        "target": { "type": "users", "id": 1 },
        "gift_product_id": 999,
        "bundle": [{ "item": { "type": "products", "id": 999 }, "quantity": 20 }, { "quantity": 1 }],
    }))
    .await
    .assert_redirect_back_with_errors(&[
        "discount",
        "channel",
        "days.1",
        "conditions",
        "target",
        "gift_product_id",
        "bundle.0.item",
        "bundle.0.quantity",
        "bundle.1.item",
    ]);

    // A known table needs a row of it, and a PIN all its digits.
    post(json!({ "code": "BAD2", "discount": 10, "channel": "in_store", "pin": "12a4", "target": { "type": "products", "id": 999 } }))
        .await
        .assert_redirect_back_with_errors(&["pin", "target"]);
    post(json!({ "code": "BAD2", "discount": 10, "channel": "both", "pin": "123", "target": { "type": "products", "id": 999 } }))
        .await
        .assert_redirect_back_with_errors(&["pin", "target"]);
    post(json!({ "code": "BAD3", "discount": 10, "target": { "type": "products" } }))
        .await
        .assert_redirect_back_with_errors(&["target"]);
    app.assert_database_missing("coupons", json!({ "code": "BAD2" })).await;
}

#[laravel::test]
async fn a_table_select_pages_through_its_rows(app: Application) {
    let admin = admin().await;
    let get = |query: &str| {
        app.get(format!("/admin/coupons/options/gift_product_id?{query}"))
            .acting_as(&admin)
            .header("Accept", "application/json")
    };

    let page = get("table=1").await.assert_ok().json();
    assert_eq!(page["total"], 5);
    assert_eq!(page["page"], 1);
    assert_eq!(page["lastPage"], 1);
    // In title order, with the modal's columns.
    assert_eq!(page["rows"][0]["label"], "4K Monitor");
    assert_eq!(page["rows"][0]["cells"]["sku"], "MN-003");
    assert_eq!(page["rows"][0]["cells"]["stock"], 8);

    let mice = get("table=1&search=Mouse").await.assert_ok().json();
    assert_eq!(mice["total"], 2);
    assert_eq!(mice["rows"].as_array().unwrap().len(), 2);
    // A page past the last shows the last.
    assert_eq!(get("table=1&page=9").await.json()["page"], 1);

    // The chosen row's label, for an edit form.
    let gaming = id_of("products", "sku", "MS-005").await;
    let labels = get(&format!("values={gaming}")).await.assert_ok().json();
    assert_eq!(labels["options"][0]["label"], "Gaming Mouse");

    // Only a table select answers with a table.
    app.get("/admin/products/options/category_id?table=1")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await
        .assert_not_found();
}
