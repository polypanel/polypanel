//! Field options: hints, icons, read-only fields, autofocus, masks, autocomplete, and repeaters
//! that clone items, title them, and show as a table.

use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::testing::ResourceTest;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

const LAYOUTS: &[&str] = &["section", "grid", "fieldset", "tabs", "tab", "wizard", "step"];

/// A field of a form, found by name anywhere in its layouts (whose names come from their labels).
fn field<'a>(fields: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
    for field in fields.as_array()? {
        let layout = LAYOUTS.contains(&field["kind"].as_str().unwrap_or_default());
        if field["name"] == name && !layout {
            return Some(field);
        }
        for nested in ["schema", "tabs"] {
            if let Some(found) = field.get(nested).and_then(|children| self::field(children, name)) {
                return Some(found);
            }
        }
    }
    None
}

#[laravel::test]
async fn the_form_carries_the_field_options(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/products/create").acting_as(&admin).await;
    let fields = page.assert_inertia().prop("form.fields").cloned().unwrap();
    let get = |name: &str| {
        field(&fields, name)
            .unwrap_or_else(|| panic!("no field {name}"))
            .clone()
    };

    assert_eq!(get("name")["autofocus"], true);
    assert_eq!(get("sku")["hint"], "Such as KB-001");
    assert_eq!(get("sku")["autocomplete"], "off");
    assert_eq!(get("stock")["suffixIcon"], "archive-box");
    assert_eq!(get("updated_at")["readOnly"], true);
    assert_eq!(get("updated_at")["hintIcon"], "clock");
    assert_eq!(get("variants")["cloneable"], true);
    assert_eq!(get("variants")["itemLabel"], ":name (:sku)");
    assert_eq!(get("price_tiers")["table"], true);
    // Options left out stay out of the JSON.
    assert!(get("name").get("readOnly").is_none());
    assert!(get("name").get("mask").is_none());

    ResourceTest::new(&app, "customers")
        .acting_as(&admin)
        .create_page()
        .await
        .assert_field_exists("phone");
    let customers = app.get("/admin/customers/create").acting_as(&admin).await;
    let fields = customers.assert_inertia().prop("form.fields").cloned().unwrap();
    assert_eq!(field(&fields, "phone").unwrap()["mask"], "+99 999 999 9999");
    assert_eq!(field(&fields, "email").unwrap()["prefixIcon"], "envelope");
}

#[laravel::test]
async fn read_only_fields_are_never_saved(app: Application) {
    let admin = admin().await;
    let products = ResourceTest::new(&app, "products").acting_as(&admin);
    products
        .create(json!({
            "name": "Desk Mat", "sku": "DM-001", "price": 19, "stock": 3, "status": "draft",
            "updated_at": "2001-01-01 00:00:00",
        }))
        .await
        .assert_saved();
    app.assert_database_missing(
        "products",
        json!({ "sku": "DM-001", "updated_at": "2001-01-01 00:00:00" }),
    )
    .await;

    let mat = laravel::db::table("products")
        .filter(laravel::db::col("sku").eq("DM-001"))
        .first::<polypanel::record::Record>()
        .await
        .unwrap()
        .unwrap()
        .0;
    products
        .edit(
            &mat["id"],
            json!({
                "name": "Desk Mat", "sku": "DM-001", "price": 19, "stock": 3, "status": "draft",
                "updated_at": "2001-01-01 00:00:00",
            }),
        )
        .await
        .assert_saved();
    app.assert_database_missing(
        "products",
        json!({ "sku": "DM-001", "updated_at": "2001-01-01 00:00:00" }),
    )
    .await;
    // The edit page shows the stored value.
    let stored = laravel::db::table("products")
        .filter(laravel::db::col("sku").eq("DM-001"))
        .first::<polypanel::record::Record>()
        .await
        .unwrap()
        .unwrap()
        .0;
    products
        .edit_page(&mat["id"])
        .await
        .assert_value("updated_at", stored["updated_at"].clone());
}

#[laravel::test]
async fn masked_fields_take_only_values_that_fit(app: Application) {
    let admin = admin().await;
    let customers = ResourceTest::new(&app, "customers").acting_as(&admin);
    let customer = |email: &str, phone: serde_json::Value| json!({ "name": "Mona", "email": email, "country": "EG", "is_active": true, "phone": phone });

    customers
        .create(customer("one@example.com", json!("0100 123 4567")))
        .await
        .assert_errors(["phone"]);
    customers
        .create(customer("two@example.com", json!("+20 100 123 456")))
        .await
        .assert_errors(["phone"]);
    customers
        .create(customer("three@example.com", json!("+20 100 123 4567")))
        .await
        .assert_saved();
    // An empty masked field is fine when it isn't required.
    customers
        .create(customer("four@example.com", json!(null)))
        .await
        .assert_saved();
    app.assert_database_has(
        "customers",
        json!({ "email": "three@example.com", "phone": "+20 100 123 4567" }),
    )
    .await;
}

#[laravel::test]
async fn table_repeaters_save_and_validate_each_row(app: Application) {
    let admin = admin().await;
    let products = ResourceTest::new(&app, "products").acting_as(&admin);
    let product = |tiers: serde_json::Value| json!({ "name": "Desk Mat", "sku": "DM-001", "price": 19, "stock": 3, "status": "draft", "price_tiers": tiers });

    products
        .create(product(
            json!([{ "min_quantity": 1, "price": 18 }, { "min_quantity": 10, "price": null }]),
        ))
        .await
        .assert_errors(["price_tiers.0.min_quantity", "price_tiers.1.price"]);
    products
        .create(product(
            json!([{ "min_quantity": 10, "price": 17 }, { "min_quantity": 50, "price": 15 }]),
        ))
        .await
        .assert_saved();
    let mat = laravel::db::table("products")
        .filter(laravel::db::col("sku").eq("DM-001"))
        .first::<polypanel::record::Record>()
        .await
        .unwrap()
        .unwrap()
        .0;
    products.edit_page(&mat["id"]).await.assert_value(
        "price_tiers",
        json!([{ "min_quantity": 10, "price": 17 }, { "min_quantity": 50, "price": 15 }]),
    );
}
