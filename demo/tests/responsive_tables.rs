//! Card layouts, columns that wait for wider screens, deferred rows, and polling.

use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

#[laravel::test]
async fn tables_describe_their_layout(app: Application) {
    let admin = admin().await;

    // Products are cards below `lg`, refresh every half minute, and keep three columns for wide
    // screens.
    let page = app.get("/admin/products").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    inertia
        .equals("table.layout", json!({ "type": "split", "from": "lg" }))
        .equals("table.poll", 30)
        .equals("table.deferLoading", false)
        .equals("table.contentGrid", json!({}));
    let columns = inertia.prop("table.columns").unwrap().as_array().unwrap().clone();
    let later: Vec<&str> = columns
        .iter()
        .filter(|column| column["visibleFrom"] == "xl")
        .map(|column| column["name"].as_str().unwrap())
        .collect();
    assert_eq!(later, ["rating", "color", "updated_at"]);
    assert!(
        columns
            .iter()
            .all(|column| column["visibleFrom"].is_null() || column["visibleFrom"] == "xl")
    );

    // Collections are always cards, in a grid, and load after the page.
    app.get("/admin/catalog/collections")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("table.layout", json!({ "type": "stack" }))
        .equals("table.contentGrid", json!({ "md": 2, "xl": 3 }))
        .equals("table.deferLoading", true)
        .equals("table.poll", json!(null));

    // A plain table stays rows and columns.
    app.get("/admin/customers")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("table.layout", json!({ "type": "table" }))
        .equals("table.poll", json!(null));
}

#[laravel::test]
async fn a_deferred_table_renders_the_page_first_and_the_rows_after(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/catalog/collections").acting_as(&admin).await;
    let first = page.assert_inertia();
    // The first render has the table, but not its rows: the page asks for them right after.
    first
        .has("table.columns")
        .has("query")
        .missing("records")
        .missing("summaries")
        .deferred("default", &["records", "summaries"]);

    let rows = first.reload_only(&["records", "summaries"]).await;
    rows.has("records.data").missing("table");
    let total = laravel::db::table("collections").count().await.unwrap();
    assert!(total > 0);
    assert_eq!(rows.prop("records.total").unwrap(), &json!(total));
    assert_eq!(
        rows.prop("records.data").unwrap().as_array().unwrap().len() as u64,
        total
    );

    // The rows follow the search, as they would without deferring.
    let page = app
        .get("/admin/catalog/collections?search=no-such-collection")
        .acting_as(&admin)
        .await;
    let searched = page.assert_inertia().reload_only(&["records"]).await;
    searched.equals("records.total", 0);
}

#[laravel::test]
async fn polling_reloads_only_the_rows(app: Application) {
    let admin = admin().await;
    let page = app
        .get("/admin/products?filters[status]=published")
        .acting_as(&admin)
        .await;
    let inertia = page.assert_inertia();
    let before = inertia.prop("records.total").unwrap().clone();

    // Another user publishes a draft between two polls.
    laravel::db::table("products")
        .filter(laravel::db::col("status").eq("draft"))
        .update(laravel::db::values! { status: "published" })
        .await
        .unwrap();

    // The poll asks for the rows, their summaries, and the filter chips, and nothing else, so
    // the page keeps the rest of its state, such as the selection.
    let polled = inertia.reload_only(&["records", "summaries", "indicators"]).await;
    polled
        .has("records.data")
        .has("summaries")
        .has("indicators")
        .missing("table")
        .missing("query");
    assert_eq!(
        polled.prop("records.total").unwrap(),
        &json!(before.as_u64().unwrap() + 1)
    );
}
