use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

/// The ID of the seeded product with this SKU.
async fn product(sku: &str) -> i64 {
    laravel::db::table("products")
        .filter(laravel::db::col("sku").eq(sku))
        .value("id")
        .await
        .unwrap()
        .unwrap()
}

#[laravel::test]
async fn the_list_page_describes_editable_columns(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/products?sort=name").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let columns = inertia.prop("table.columns").unwrap().as_array().unwrap().clone();
    let column = |name: &str| columns.iter().find(|column| column["name"] == name).unwrap().clone();

    assert_eq!(column("is_featured")["format"], json!({ "type": "toggle" }));
    assert_eq!(
        column("stock")["format"],
        json!({ "type": "text_input", "input_type": "number" })
    );
    assert_eq!(column("status")["format"]["type"], "select");
    assert_eq!(
        column("status")["format"]["options"][1],
        json!({ "value": "published", "label": "Published" })
    );

    // Toggles read as booleans, and archived products can't be edited in the table either.
    inertia
        .equals("records.data.0.sku", "MN-003")
        .equals("records.data.0.is_featured", true)
        .equals("records.data.1.sku", "KB-004")
        .equals("records.data.1._can.edit", false);
}

#[laravel::test]
async fn a_toggle_select_and_input_each_save_one_value(app: Application) {
    let admin = admin().await;
    let mouse = product("MS-002").await;
    let url = |column: &str| format!("/admin/products/{mouse}/columns/{column}");

    app.patch(url("is_featured"))
        .acting_as(&admin)
        .json(json!({ "value": true }))
        .await
        .assert_ok()
        .assert_json(json!({ "value": true }));
    app.patch(url("status"))
        .acting_as(&admin)
        .json(json!({ "value": "draft" }))
        .await
        .assert_ok()
        .assert_json(json!({ "value": "draft" }));
    app.patch(url("stock"))
        .acting_as(&admin)
        .json(json!({ "value": "75" }))
        .await
        .assert_ok()
        .assert_json(json!({ "value": 75 }));

    // Only the edited columns change, and the row's other values stay.
    app.assert_database_has(
        "products",
        json!({ "sku": "MS-002", "is_featured": true, "status": "draft", "stock": 75, "name": "Wireless Mouse" }),
    )
    .await;
}

#[laravel::test]
async fn editable_columns_validate_their_values(app: Application) {
    let admin = admin().await;
    let mouse = product("MS-002").await;
    let url = |column: &str| format!("/admin/products/{mouse}/columns/{column}");
    let send = |column: &str, value: serde_json::Value| {
        app.patch(url(column))
            .acting_as(&admin)
            .header("Accept", "application/json")
            .json(json!({ "value": value }))
    };

    // A select takes only its options, and the column's own rules.
    send("status", json!("deleted")).await.assert_invalid(&["status"]);
    send("status", json!("")).await.assert_invalid(&["status"]);
    // A number input takes numbers, at least 0.
    send("stock", json!("lots")).await.assert_invalid(&["stock"]);
    send("stock", json!(-3)).await.assert_invalid(&["stock"]);
    send("stock", json!(null)).await.assert_invalid(&["stock"]);
    // A toggle takes true or false.
    send("is_featured", json!("yes")).await.assert_invalid(&["is_featured"]);

    app.assert_database_has(
        "products",
        json!({ "sku": "MS-002", "status": "published", "stock": 120, "is_featured": false }),
    )
    .await;
}

#[laravel::test]
async fn only_editable_columns_on_editable_rows_are_saved(app: Application) {
    let admin = admin().await;
    let mouse = product("MS-002").await;
    let archived = product("KB-004").await;

    // A policy that denies editing the row, as for archived products.
    app.patch(format!("/admin/products/{archived}/columns/stock"))
        .acting_as(&admin)
        .json(json!({ "value": 5 }))
        .await
        .assert_status(403);
    // Columns that aren't editable, or that don't exist.
    for column in ["name", "price", "category.name", "nothing"] {
        app.patch(format!("/admin/products/{mouse}/columns/{column}"))
            .acting_as(&admin)
            .json(json!({ "value": "changed" }))
            .await
            .assert_not_found();
    }
    app.patch("/admin/products/999999/columns/stock")
        .acting_as(&admin)
        .json(json!({ "value": 5 }))
        .await
        .assert_not_found();
    // Guests get a 401.
    app.patch(format!("/admin/products/{mouse}/columns/stock"))
        .header("Accept", "application/json")
        .json(json!({ "value": 5 }))
        .await
        .assert_status(401);

    app.assert_database_has("products", json!({ "sku": "KB-004", "stock": 0 }))
        .await;
    app.assert_database_has(
        "products",
        json!({ "sku": "MS-002", "name": "Wireless Mouse", "price": 49.5 }),
    )
    .await;
}
