//! Color and checkbox columns, column groups, tooltips, alignment, and relative times: the
//! products and coupons tables.

use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

async fn coupon(code: &str) -> i64 {
    laravel::db::table("coupons")
        .filter(col("code").eq(code))
        .value("id")
        .await
        .unwrap()
        .unwrap()
}

fn column(columns: &serde_json::Value, name: &str) -> serde_json::Value {
    columns
        .as_array()
        .unwrap()
        .iter()
        .find(|column| column["name"] == name)
        .unwrap_or_else(|| panic!("no column {name}"))
        .clone()
}

#[laravel::test]
async fn the_list_page_describes_the_new_columns(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/products").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let columns = inertia.prop("table.columns").unwrap().clone();

    assert_eq!(column(&columns, "color")["format"], json!({ "type": "color" }));
    // Price and stock share a heading; price sits at the end of its cells.
    assert_eq!(column(&columns, "price")["group"], "Inventory");
    assert_eq!(column(&columns, "stock")["group"], "Inventory");
    assert_eq!(column(&columns, "price")["alignment"], "end");
    assert_eq!(column(&columns, "name").get("group"), None);
    assert_eq!(column(&columns, "name").get("alignment"), None);
    // A tooltip, and a centered toggle.
    let featured = column(&columns, "is_featured");
    assert_eq!(featured["tooltip"], "Featured products show first in the storefront.");
    assert_eq!(featured["alignment"], "center");
    // A relative time is a date and time shown as the time since it.
    let updated = column(&columns, "updated_at");
    assert_eq!(updated["since"], true);
    assert_eq!(updated["format"], json!({ "type": "date_time" }));
    assert!(inertia.prop("records.data.0.updated_at").unwrap().is_string());

    let coupons = app.get("/admin/coupons").acting_as(&admin).await;
    let inertia = coupons.assert_inertia();
    let columns = inertia.prop("table.columns").unwrap().clone();
    assert_eq!(column(&columns, "is_active")["format"], json!({ "type": "checkbox" }));
    assert_eq!(column(&columns, "discount")["tooltip"], ":value% off the order");
    // A date column keeps its format when it shows the time since.
    assert_eq!(column(&columns, "expires_on")["format"], json!({ "type": "date" }));
    assert_eq!(column(&columns, "expires_on")["since"], true);
}

#[laravel::test]
async fn a_checkbox_column_saves_for_those_who_may_edit(app: Application) {
    let admin = admin().await;
    let winter = coupon("WINTER25").await;
    let url = format!("/admin/coupons/{winter}/columns/is_active");

    app.patch(&url)
        .acting_as(&admin)
        .json(json!({ "value": false }))
        .await
        .assert_ok()
        .assert_json(json!({ "value": false }));
    app.assert_database_has("coupons", json!({ "id": winter, "is_active": false }))
        .await;

    // Only on or off.
    app.patch(&url)
        .acting_as(&admin)
        .json(json!({ "value": "maybe" }))
        .await
        .assert_invalid(&["is_active"]);

    // Shoppers may look, not change.
    let shopper = create!(User::factory() { email: "shopper@shop.test" }).await.unwrap();
    app.patch(&url)
        .acting_as(&shopper)
        .json(json!({ "value": true }))
        .await
        .assert_forbidden();
    app.assert_database_has("coupons", json!({ "id": winter, "is_active": false }))
        .await;

    // A column that only shows can't be saved.
    app.patch(format!("/admin/coupons/{winter}/columns/created_at"))
        .acting_as(&admin)
        .json(json!({ "value": "2026-01-01" }))
        .await
        .assert_not_found();
}
