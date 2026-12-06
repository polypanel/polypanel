//! The demo's resources, tested with PolyPanel's own helpers, `polypanel::testing`.

use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::testing::ResourceTest;

async fn staff() -> User {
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

#[laravel::test]
async fn the_product_list_searches_filters_and_sorts(app: Application) {
    let staff = staff().await;
    let products = ResourceTest::new(&app, "products").acting_as(&staff);

    products
        .list()
        .await
        .assert_count(5)
        .assert_column_exists("price")
        .assert_filter_exists("status")
        .assert_action_exists("publish")
        .assert_bulk_action_exists("change_status")
        .assert_header_action_exists("quick_add")
        .assert_action_hidden_for("publish", "sku", "MS-005");

    products
        .search("keyboard")
        .list()
        .await
        .assert_can_see("name", ["Mechanical Keyboard", "Ergonomic Keyboard"])
        .assert_cannot_see("name", ["Gaming Mouse"]);
    products
        .filter("status", "draft")
        .list()
        .await
        .assert_count(1)
        .assert_can_see("sku", ["MN-003"]);
    products
        .sort_desc("price")
        .list()
        .await
        .assert_order("sku", ["MN-003", "KB-001", "KB-004", "MS-005", "MS-002"]);
}

#[laravel::test]
async fn products_are_created_edited_and_deleted(app: Application) {
    let staff = staff().await;
    let products = ResourceTest::new(&app, "products").acting_as(&staff);

    products
        .create_page()
        .await
        .assert_field_exists("sku")
        .assert_field_exists("published_at")
        .assert_field_required("name")
        .assert_field_missing("secret")
        .assert_value("stock", 0);

    products.create(json!({})).await.assert_errors(["name", "sku", "price"]);
    products
        .create(json!({ "name": "Desk Mat", "sku": "KB-001", "price": 19, "stock": 3, "status": "draft" }))
        .await
        .assert_errors(["sku"]);
    products
        .create(json!({ "name": "Desk Mat", "sku": "DM-001", "price": 19, "stock": 3, "status": "draft" }))
        .await
        .assert_saved();
    products
        .search("Desk Mat")
        .list()
        .await
        .assert_can_see("sku", ["DM-001"]);

    let mat = sku_key("DM-001").await;
    products.edit_page(&mat).await.assert_value("name", "Desk Mat");
    products
        .edit(
            &mat,
            json!({ "name": "Large Desk Mat", "sku": "DM-001", "price": 24, "stock": 3, "status": "draft" }),
        )
        .await
        .assert_saved();
    products.view(&mat).await.assert_sees("name", "Large Desk Mat");

    products.delete(&mat).await.assert_saved();
    products.search("Desk Mat").list().await.assert_count(0);
}

#[laravel::test]
async fn product_actions_run_through_the_helpers(app: Application) {
    let staff = staff().await;
    let products = ResourceTest::new(&app, "products").acting_as(&staff);
    let monitor = sku_key("MN-003").await;

    products.view(&monitor).await.assert_action_exists("restock");
    products
        .record_action("restock", monitor.clone(), json!({ "quantity": 0 }))
        .await
        .assert_errors(["quantity"]);
    products
        .record_action("publish", monitor.clone(), json!({}))
        .await
        .assert_saved();
    // Published products can't be published again.
    products
        .record_action("publish", monitor.clone(), json!({}))
        .await
        .assert_forbidden();
    products
        .bulk_action("change_status", [monitor.clone()], json!({ "status": "archived" }))
        .await
        .assert_saved();
    products.view(&monitor).await.assert_sees("status", "archived");
}

#[laravel::test]
async fn the_helpers_work_in_other_panels_and_tenants(app: Application) {
    let member = User::query()
        .filter(User::email.eq("test@example.com"))
        .first()
        .await
        .unwrap()
        .unwrap();
    let tasks = ResourceTest::new(&app, "tasks")
        .panel("workspace")
        .tenant("dubai")
        .acting_as(&member);

    tasks
        .list()
        .await
        .assert_count(2)
        .assert_cannot_see("title", ["Restock keyboards"]);
    tasks
        .create(json!({ "title": "Count the till", "status": "todo" }))
        .await
        .assert_redirect_to("/workspace/dubai/tasks");
    tasks.list().await.assert_can_see("title", ["Count the till"]);

    // Guests are sent to log in; and a shopper can't create coupons.
    ResourceTest::new(&app, "products")
        .list()
        .await
        .response()
        .assert_redirect_to("/admin/login");
    let shopper = create!(User::factory() { email: "shopper@shop.test" }).await.unwrap();
    ResourceTest::new(&app, "coupons")
        .acting_as(&shopper)
        .create(json!({ "code": "FREE", "discount": 100 }))
        .await
        .assert_forbidden();
}
