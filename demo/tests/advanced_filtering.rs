//! The query builder filter, multi-select filters, and per-column search on the products table.

use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

/// `text` for a URL's query string.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// The SKUs the products list shows for `query`, in SKU order.
async fn skus(app: &Application, admin: &User, query: &str) -> Vec<String> {
    let page = app
        .get(format!("/admin/products?sort=name&per_page=50&{query}"))
        .acting_as(admin)
        .await;
    let mut skus: Vec<String> = page
        .assert_inertia()
        .prop("records.data")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["sku"].as_str().unwrap().to_owned())
        .collect();
    skus.sort();
    skus
}

/// The products list filtered by the query builder's `rules`.
async fn ruled(app: &Application, admin: &User, rules: serde_json::Value) -> Vec<String> {
    skus(app, admin, &format!("filters[rules]={}", encode(&rules.to_string()))).await
}

#[laravel::test]
async fn the_table_describes_its_advanced_filters(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/products").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let filters = inertia.prop("table.filters").unwrap().as_array().unwrap().clone();
    let filter = |name: &str| filters.iter().find(|filter| filter["name"] == name).unwrap().clone();

    assert_eq!(filter("status")["multiple"], true);
    let rules = filter("rules");
    assert_eq!(rules["type"], "query_builder");
    assert_eq!(rules["label"], "Advanced");
    let constraints = rules["constraints"].as_array().unwrap();
    let constraint = |name: &str| constraints.iter().find(|item| item["name"] == name).unwrap().clone();
    assert_eq!(constraint("price")["kind"], "number");
    assert_eq!(constraint("price")["operators"][4], "lt");
    assert_eq!(constraint("is_featured")["operators"], json!(["is_true", "is_false"]));
    assert_eq!(constraint("status")["options"][0]["value"], "draft");
    // A relationship constraint's options are the related rows.
    assert_eq!(constraint("category_id")["label"], "Category");
    assert_eq!(constraint("category_id")["options"][0]["label"], "Keyboards");

    inertia.equals("table.searchableIndividually", true);
    let columns = inertia.prop("table.columns").unwrap().as_array().unwrap().clone();
    let searchable: Vec<&str> = columns
        .iter()
        .filter(|column| column["searchableIndividually"] == true)
        .map(|column| column["name"].as_str().unwrap())
        .collect();
    assert_eq!(searchable, ["name", "category.name"]);
}

#[laravel::test]
async fn a_multiple_select_filter_matches_any_of_its_values(app: Application) {
    let admin = admin().await;
    assert_eq!(
        skus(&app, &admin, "filters[status]=draft,archived").await,
        ["KB-004", "MN-003"]
    );
    // One value still works, and unknown ones match nothing.
    assert_eq!(skus(&app, &admin, "filters[status]=draft").await, ["MN-003"]);
    assert!(skus(&app, &admin, "filters[status]=gone").await.is_empty());

    app.get("/admin/products?filters[status]=draft,archived")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("indicators.0.label", "Status: Draft, Archived")
        .equals("indicators.0.remove", json!(["status"]));
}

#[laravel::test]
async fn columns_search_on_their_own(app: Application) {
    let admin = admin().await;
    assert_eq!(
        skus(&app, &admin, "column_search[name]=mouse").await,
        ["MS-002", "MS-005"]
    );
    assert_eq!(
        skus(&app, &admin, "column_search[category.name]=key").await,
        ["KB-001", "KB-004"]
    );
    // Both boxes, and the table's search, have to match.
    assert_eq!(
        skus(
            &app,
            &admin,
            "column_search[name]=mechanical&column_search[category.name]=key"
        )
        .await,
        ["KB-001"]
    );
    assert!(
        skus(&app, &admin, "column_search[name]=mouse&search=keyboard")
            .await
            .is_empty()
    );
    // Columns without a box of their own are left alone.
    assert_eq!(skus(&app, &admin, "column_search[status]=nothing").await.len(), 5);

    // The page keeps what the boxes hold.
    app.get("/admin/products?column_search[name]=mouse")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("query.columnSearch.name", "mouse");
}

#[laravel::test]
async fn the_query_builder_joins_rules_with_and_and_groups_with_or(app: Application) {
    let admin = admin().await;
    let mice: i64 = laravel::db::table("categories")
        .filter(col("slug").eq("mice"))
        .value("id")
        .await
        .unwrap()
        .unwrap();
    let rule = |constraint: &str, operator: &str, value: serde_json::Value| json!({ "constraint": constraint, "operator": operator, "value": value });

    assert_eq!(
        ruled(&app, &admin, json!([[rule("price", "gt", json!("100"))]])).await,
        ["KB-001", "MN-003"]
    );
    // And within a group.
    assert_eq!(
        ruled(
            &app,
            &admin,
            json!([[
                rule("price", "gt", json!(100)),
                rule("status", "is", json!(["published"]))
            ]])
        )
        .await,
        ["KB-001"]
    );
    // Or between groups.
    assert_eq!(
        ruled(
            &app,
            &admin,
            json!([[rule("price", "gte", json!(300))], [rule("stock", "eq", json!(0))]])
        )
        .await,
        ["KB-004", "MN-003"]
    );
    assert_eq!(
        ruled(
            &app,
            &admin,
            json!([[rule("category_id", "is", json!([mice.to_string()]))]])
        )
        .await,
        ["MS-002", "MS-005"]
    );
    assert_eq!(
        ruled(
            &app,
            &admin,
            json!([[rule("published_at", "before", json!("2026-11-01"))]])
        )
        .await,
        ["KB-001"]
    );
    assert_eq!(
        ruled(&app, &admin, json!([[rule("published_at", "on", json!("2026-12-01"))]])).await,
        ["MS-005"]
    );
    assert_eq!(
        ruled(&app, &admin, json!([[rule("published_at", "is_blank", json!(null))]])).await,
        ["KB-004", "MN-003"]
    );
    assert_eq!(
        ruled(&app, &admin, json!([[rule("is_featured", "is_true", json!(null))]])).await,
        ["KB-001", "MN-003", "MS-005"]
    );
    assert_eq!(
        ruled(&app, &admin, json!([[rule("name", "starts_with", json!("Gaming"))]])).await,
        ["MS-005"]
    );
    assert_eq!(
        ruled(
            &app,
            &admin,
            json!([[rule("status", "is_not", json!(["published", "draft"]))]])
        )
        .await,
        ["KB-004"]
    );

    // The rules come back as they were sent, and show as one chip.
    let rules = json!([[rule("price", "gt", json!("100"))], [rule("stock", "eq", json!(0))]]).to_string();
    app.get(format!("/admin/products?filters[rules]={}", encode(&rules)))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("query.filters.rules", &rules)
        .equals("indicators.0.label", "Advanced: 2 rules")
        .equals("indicators.0.remove", json!(["rules"]));
}

#[laravel::test]
async fn rules_are_bound_never_written_into_the_sql(app: Application) {
    let admin = admin().await;
    let rule = |constraint: &str, operator: &str, value: serde_json::Value| json!({ "constraint": constraint, "operator": operator, "value": value });

    // A quote in a value is just text to look for.
    assert!(
        ruled(&app, &admin, json!([[rule("name", "contains", json!("' OR '1'='1"))]]))
            .await
            .is_empty()
    );
    assert!(
        ruled(
            &app,
            &admin,
            json!([[rule("sku", "equals", json!("x'; DROP TABLE products; --"))]])
        )
        .await
        .is_empty()
    );
    // Rules that don't fit a constraint are left out, so they filter nothing.
    for rules in [
        json!([[rule("price; DROP TABLE products", "gt", json!(1))]]),
        json!([[rule("price", "gt) OR (1=1", json!(1))]]),
        json!([[rule("price", "gt", json!("1 OR 1=1"))]]),
        json!([[rule("published_at", "on", json!("2026-12-01' OR '1'='1"))]]),
        json!([[rule("stock", "contains", json!("1"))]]),
        json!({ "constraint": "price" }),
    ] {
        assert_eq!(ruled(&app, &admin, rules).await.len(), 5);
    }
    assert_eq!(skus(&app, &admin, "filters[rules]=not%20json").await.len(), 5);
    // The table is all there.
    assert_eq!(laravel::db::table("products").count().await.unwrap(), 5);
}
