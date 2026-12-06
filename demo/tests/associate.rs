//! Associating existing records with a has-many relation manager's owner, and dissociating them:
//! a category's products.

use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

async fn category(slug: &str) -> i64 {
    laravel::db::table("categories")
        .filter(col("slug").eq(slug))
        .value("id")
        .await
        .unwrap()
        .unwrap()
}

async fn product(sku: &str) -> i64 {
    laravel::db::table("products")
        .filter(col("sku").eq(sku))
        .value("id")
        .await
        .unwrap()
        .unwrap()
}

async fn category_of(sku: &str) -> Option<i64> {
    laravel::db::table("products")
        .filter(col("sku").eq(sku))
        .value("category_id")
        .await
        .unwrap()
}

#[laravel::test]
async fn the_manager_offers_association_to_editors(app: Application) {
    let admin = admin().await;
    let keyboards = category("keyboards").await;
    let base = format!("/admin/catalog/categories/{keyboards}");

    app.get(format!("{base}/edit"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("relationManagers.0.canAssociate", true)
        .equals("relationManagers.0.canAttach", false);
    // The view page only reads.
    app.get(&base)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("relationManagers.0.canAssociate", false);

    // Published products stay; others can be taken out.
    let rows = app
        .get(format!("{base}/relations/products"))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    let rows: serde_json::Value = rows.json();
    let can_dissociate = |sku: &str| {
        rows["records"]["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["sku"] == sku)
            .unwrap()["_can"]["dissociate"]
            .clone()
    };
    assert_eq!(can_dissociate("KB-001"), json!(false));
    assert_eq!(can_dissociate("KB-004"), json!(true));

    // Other relation managers don't associate.
    let collection: i64 = laravel::db::table("collections").value("id").await.unwrap().unwrap();
    app.get(format!("/admin/catalog/collections/{collection}/edit"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("relationManagers.0.canAssociate", false);
}

#[laravel::test]
async fn dissociating_clears_the_foreign_key_and_associating_sets_it(app: Application) {
    let admin = admin().await;
    let keyboards = category("keyboards").await;
    let mice = category("mice").await;
    let ergonomic = product("KB-004").await;

    app.post(format!(
        "/admin/catalog/categories/{keyboards}/relations/products/dissociate"
    ))
    .acting_as(&admin)
    .from(&format!("/admin/catalog/categories/{keyboards}/edit"))
    .json(json!({ "records": [ergonomic] }))
    .await
    .assert_redirect_to(format!("/admin/catalog/categories/{keyboards}/edit"));
    assert_eq!(category_of("KB-004").await, None);
    // The product itself is kept.
    app.assert_database_has("products", json!({ "sku": "KB-004" })).await;

    // Only products in no category are offered.
    let options = app
        .get(format!(
            "/admin/catalog/categories/{mice}/relations/products/attachable"
        ))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    let options: serde_json::Value = options.json();
    assert_eq!(
        options["options"],
        json!([{ "value": ergonomic.to_string(), "label": "Ergonomic Keyboard" }])
    );

    // A product in another category is left where it is.
    let mechanical = product("KB-001").await;
    app.post(format!("/admin/catalog/categories/{mice}/relations/products/associate"))
        .acting_as(&admin)
        .json(json!({ "records": [ergonomic, mechanical] }))
        .await
        .assert_redirect();
    assert_eq!(category_of("KB-004").await, Some(mice));
    assert_eq!(category_of("KB-001").await, Some(keyboards));

    // Nothing chosen.
    app.post(format!("/admin/catalog/categories/{mice}/relations/products/associate"))
        .acting_as(&admin)
        .json(json!({ "records": [] }))
        .await
        .assert_invalid(&["records"]);
}

#[laravel::test]
async fn several_products_dissociate_at_once(app: Application) {
    let admin = admin().await;
    let mice = category("mice").await;
    let wireless = product("MS-002").await;
    let gaming = product("MS-005").await;
    // Both are published: unpublish them first.
    laravel::db::table("products")
        .filter(col("category_id").eq(mice))
        .update(laravel::db::Values::new().set("status", "draft"))
        .await
        .unwrap();
    app.post(format!(
        "/admin/catalog/categories/{mice}/relations/products/dissociate"
    ))
    .acting_as(&admin)
    .json(json!({ "records": [wireless, gaming] }))
    .await
    .assert_redirect();
    assert_eq!(category_of("MS-002").await, None);
    assert_eq!(category_of("MS-005").await, None);
}

#[laravel::test]
async fn policies_decide_who_associates_and_what_is_dissociated(app: Application) {
    let admin = admin().await;
    let keyboards = category("keyboards").await;
    let mice = category("mice").await;
    let base = format!("/admin/catalog/categories/{keyboards}/relations/products");

    // A published product can't be taken out.
    let mechanical = product("KB-001").await;
    app.post(format!("{base}/dissociate"))
        .acting_as(&admin)
        .json(json!({ "records": [mechanical] }))
        .await
        .assert_status(403);
    assert_eq!(category_of("KB-001").await, Some(keyboards));

    // Nor a product of another category, through this one.
    let gaming = product("MS-005").await;
    app.post(format!("{base}/dissociate"))
        .acting_as(&admin)
        .json(json!({ "records": [gaming] }))
        .await
        .assert_not_found();
    assert_eq!(category_of("MS-005").await, Some(mice));

    // Visitors don't move products.
    let visitor = create!(User::factory() { email: "visitor@example.org" }).await.unwrap();
    app.get(format!("/admin/catalog/categories/{keyboards}/edit"))
        .acting_as(&visitor)
        .await
        .assert_inertia()
        .equals("relationManagers.0.canAssociate", false);
    app.get(format!("{base}/attachable"))
        .acting_as(&visitor)
        .header("Accept", "application/json")
        .await
        .assert_status(403);
    app.post(format!("{base}/associate"))
        .acting_as(&visitor)
        .json(json!({ "records": [gaming] }))
        .await
        .assert_status(403);
    let ergonomic = product("KB-004").await;
    app.post(format!("{base}/dissociate"))
        .acting_as(&visitor)
        .json(json!({ "records": [ergonomic] }))
        .await
        .assert_status(403);
    assert_eq!(category_of("KB-004").await, Some(keyboards));

    // A many-to-many relation manager attaches instead.
    let collection: i64 = laravel::db::table("collections").value("id").await.unwrap().unwrap();
    app.post(format!(
        "/admin/catalog/collections/{collection}/relations/products/associate"
    ))
    .acting_as(&admin)
    .json(json!({ "records": [gaming] }))
    .await
    .assert_not_found();
}
