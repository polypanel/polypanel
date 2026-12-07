//! How actions show: groups behind a menu button, styles, slide-overs, modal widths, and select
//! actions.

use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

async fn sku_key(sku: &str) -> serde_json::Value {
    laravel::db::table("products")
        .filter(laravel::db::col("sku").eq(sku))
        .first::<polypanel::record::Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .clone()
}

/// The action called `name` in one of the list page's action lists.
fn action<'a>(table: &'a serde_json::Value, list: &str, name: &str) -> &'a serde_json::Value {
    table[list]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["name"] == name)
        .unwrap_or_else(|| panic!("no {list} action {name}"))
}

#[laravel::test]
async fn actions_carry_their_style_group_and_modal(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/products").acting_as(&admin).await;
    let table = page.assert_inertia().prop("table").cloned().unwrap();

    // Styles, slide-overs, and modal widths.
    assert_eq!(action(&table, "actions", "publish")["style"], "icon");
    assert_eq!(action(&table, "actions", "restock")["style"], json!(null));
    assert_eq!(action(&table, "actions", "restock")["slideOver"], true);
    assert_eq!(action(&table, "headerActions", "quick_add")["modalWidth"], "2xl");
    assert_eq!(action(&table, "headerActions", "quick_add")["group"], json!(null));

    // Two bulk actions share one group; the other bulk action stands alone.
    let feature = &action(&table, "bulkActions", "feature")["group"];
    assert_eq!(feature["label"], "Featured");
    assert_eq!(feature["icon"], "check-circle");
    assert_eq!(action(&table, "bulkActions", "unfeature")["group"], *feature);
    assert_eq!(action(&table, "bulkActions", "change_status")["group"], json!(null));

    // The header's tools group holds a select action, whose options are the statuses.
    let tools = &action(&table, "headerActions", "archive_drafts")["group"];
    assert_eq!(tools["label"], "Tools");
    let select = action(&table, "headerActions", "feature_status");
    assert_eq!(select["group"], *tools);
    assert_eq!(select["select"], true);
    assert_eq!(select["form"]["fields"][0]["name"], "value");
    assert_eq!(select["form"]["fields"][0]["options"].as_array().unwrap().len(), 3);

    // The view page's actions say the same.
    let monitor = sku_key("MN-003").await;
    app.get(format!("/admin/products/{monitor}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("actions.0.name", "publish")
        .equals("actions.0.style", "icon")
        .equals("actions.1.slideOver", true);
}

#[laravel::test]
async fn grouped_and_select_actions_run_like_the_others(app: Application) {
    let admin = admin().await;
    let monitor = sku_key("MN-003").await;
    let mouse = sku_key("MS-002").await;

    app.post("/admin/products/actions/bulk/feature")
        .acting_as(&admin)
        .json(json!({ "_ids": [monitor.clone(), mouse.clone()] }))
        .await
        .assert_redirect();
    app.assert_database_has("products", json!({ "sku": "MN-003", "is_featured": true }))
        .await;
    app.post("/admin/products/actions/bulk/unfeature")
        .acting_as(&admin)
        .json(json!({ "_ids": [monitor, mouse] }))
        .await
        .assert_redirect();
    app.assert_database_has("products", json!({ "sku": "MN-003", "is_featured": false }))
        .await;
    app.assert_database_has("products", json!({ "sku": "MS-002", "is_featured": false }))
        .await;

    // A select action only takes one of its options.
    app.post("/admin/products/actions/header/feature_status")
        .acting_as(&admin)
        .json(json!({ "value": "sold_out" }))
        .await
        .assert_status(422)
        .assert_invalid(&["value"]);
    app.post("/admin/products/actions/header/feature_status")
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_status(422);
    app.post("/admin/products/actions/header/feature_status")
        .acting_as(&admin)
        .json(json!({ "value": "draft" }))
        .await
        .assert_redirect();
    app.assert_database_has("products", json!({ "sku": "MN-003", "is_featured": true }))
        .await;
    app.assert_database_has("products", json!({ "sku": "MS-002", "is_featured": false }))
        .await;
}
