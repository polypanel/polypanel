use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

/// The SKUs of the products the list page shows at `query`, in order.
async fn skus(app: &Application, admin: &User, query: &str) -> Vec<String> {
    let page = app
        .get(format!("/admin/products?sort=name&{query}"))
        .acting_as(admin)
        .await;
    page.assert_inertia()
        .prop("records.data")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["sku"].as_str().unwrap().to_owned())
        .collect()
}

#[laravel::test]
async fn the_table_describes_its_filters_groups_and_empty_state(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/products").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let filters = inertia.prop("table.filters").unwrap().as_array().unwrap().clone();
    let filter = |name: &str| filters.iter().find(|filter| filter["name"] == name).unwrap().clone();

    let published = filter("published_at");
    assert_eq!(published["type"], "form");
    assert_eq!(published["label"], "Published");
    assert_eq!(published["form"]["fields"][0]["name"], "from");
    assert_eq!(published["form"]["fields"][0]["kind"], "date");
    assert_eq!(published["form"]["fields"][1]["name"], "until");
    assert_eq!(filter("price")["form"]["fields"][1]["label"], "Maximum price");

    inertia
        .equals("table.groups.0.column", "category.name")
        .equals("table.groups.0.label", "Category")
        .equals("table.groups.0.collapsible", true)
        .equals("table.groups.2.date", true)
        .equals("table.defaultGroup", serde_json::Value::Null)
        .equals("table.recordUrls", "default")
        .equals("table.persistState", true)
        .equals("table.emptyState.icon", "shopping-bag")
        .equals(
            "table.emptyState.description",
            "Products you add show here, ready to sell.",
        )
        .equals("query.group", serde_json::Value::Null)
        .equals("indicators", json!([]));
}

#[laravel::test]
async fn date_filters_bound_their_column(app: Application) {
    let admin = admin().await;
    // Published on 2026-10-03 (KB-001), 2026-11-14 (MS-002), and 2026-12-01 (MS-005).
    assert_eq!(
        skus(&app, &admin, "filters[published_at.from]=2026-11-01").await,
        ["MS-005", "MS-002"]
    );
    assert_eq!(
        skus(&app, &admin, "filters[published_at.until]=2026-11-14").await,
        ["KB-001", "MS-002"]
    );
    assert_eq!(
        skus(
            &app,
            &admin,
            "filters[published_at.from]=2026-12-01&filters[published_at.until]=2026-12-01"
        )
        .await,
        ["MS-005"]
    );
    // Something that isn't a date is left out.
    assert_eq!(
        skus(&app, &admin, "filters[published_at.from]=yesterday").await.len(),
        5
    );
}

#[laravel::test]
async fn custom_form_filters_add_their_conditions(app: Application) {
    let admin = admin().await;
    // Prices: 129 (KB-001), 49.5 (MS-002), 399.99 (MN-003), 89 (KB-004), 69 (MS-005).
    assert_eq!(
        skus(&app, &admin, "filters[price.min]=60&filters[price.max]=130").await,
        ["KB-004", "MS-005", "KB-001"]
    );
    assert_eq!(skus(&app, &admin, "filters[price.min]=300").await, ["MN-003"]);
    assert_eq!(
        skus(&app, &admin, "filters[price.min]=&filters[price.max]=")
            .await
            .len(),
        5
    );
}

#[laravel::test]
async fn active_filters_are_described_for_chips(app: Application) {
    let admin = admin().await;
    let page = app
        .get("/admin/products?filters[status]=published&filters[is_featured]=true&filters[published_at.from]=2026-11-01&filters[price.max]=100")
        .acting_as(&admin)
        .await;
    page.assert_inertia().equals(
        "indicators",
        json!([
            { "label": "Status: Published", "remove": ["status"] },
            { "label": "Featured: Yes", "remove": ["is_featured"] },
            { "label": "Published from 2026-11-01", "remove": ["published_at.from"] },
            { "label": "Maximum price: 100", "remove": ["price.max"] },
        ]),
    );
}

#[laravel::test]
async fn rows_can_be_grouped(app: Application) {
    let admin = admin().await;
    let page = app
        .get("/admin/products?sort=name&group=status")
        .acting_as(&admin)
        .await;
    let inertia = page.assert_inertia();
    let rows = inertia.prop("records.data").unwrap().as_array().unwrap().clone();
    let groups: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| (row["_group"]["title"].as_str().unwrap(), row["sku"].as_str().unwrap()))
        .collect();
    // By group first, then by the sort inside each group.
    assert_eq!(
        groups,
        [
            ("Archived", "KB-004"),
            ("Draft", "MN-003"),
            ("Published", "MS-005"),
            ("Published", "KB-001"),
            ("Published", "MS-002"),
        ]
    );
    inertia
        .equals("query.group", "status")
        .equals("query.groupDirection", "asc");

    // Descending groups, by a related column.
    let page = app
        .get("/admin/products?sort=name&group=category.name&group_direction=desc")
        .acting_as(&admin)
        .await;
    page.assert_inertia()
        .equals("records.data.0._group.title", "Monitors")
        .equals("records.data.1._group.title", "Mice")
        .equals("records.data.4._group.title", "Keyboards");

    // Dates group by day, and rows without one share a group.
    let page = app
        .get("/admin/products?sort=name&group=published_at")
        .acting_as(&admin)
        .await;
    page.assert_inertia()
        .equals("records.data.0._group", json!({ "key": "", "title": "None" }))
        .equals(
            "records.data.2._group",
            json!({ "key": "2026-10-03", "title": "2026-10-03" }),
        );

    // A column the table doesn't group by is ignored.
    let page = app.get("/admin/products?group=price").acting_as(&admin).await;
    page.assert_inertia()
        .equals("query.group", serde_json::Value::Null)
        .missing("records.data.0._group");
}

#[laravel::test]
async fn rows_link_where_the_table_says(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/catalog/categories").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let id = inertia.prop("records.data.0.id").cloned().unwrap();
    inertia.equals("table.recordUrls", "custom").equals(
        "records.data.0._url",
        format!("/admin/products?filters[category_id]={id}"),
    );

    // The products table links rows to their pages in the browser.
    app.get("/admin/products")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("records.data.0._url");
}
