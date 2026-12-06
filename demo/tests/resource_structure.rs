//! How resources are arranged: the catalog cluster, a customer's record sub-navigation, its
//! addresses (a nested resource), its notes on a page of their own, and relation groups.

use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

/// The key of the customer with the email `email`.
async fn customer(email: &str) -> i64 {
    laravel::db::table("customers")
        .filter(col("email").eq(email))
        .first::<polypanel::record::Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .as_i64()
        .unwrap()
}

/// The key of the address labelled `label`.
async fn address(label: &str) -> i64 {
    laravel::db::table("addresses")
        .filter(col("label").eq(label))
        .first::<polypanel::record::Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .as_i64()
        .unwrap()
}

#[laravel::test]
async fn clustered_resources_live_under_the_cluster(app: Application) {
    let admin = admin().await;

    // The cluster's URL opens its first resource.
    app.get("/admin/catalog")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/catalog/categories");

    let page = app.get("/admin/catalog/collections").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    inertia
        .component("PolyPanel/ListRecords")
        .equals("resource.url", "/admin/catalog/collections")
        .equals("resource.breadcrumbs.0.label", "Catalog")
        .equals("resource.breadcrumbs.0.url", "/admin/catalog")
        // The cluster's own navigation, with the current resource marked.
        .equals("panel.subNavigation.label", "Catalog")
        .has_count("panel.subNavigation.items", 2)
        .equals("panel.subNavigation.items.0.label", "Categories")
        .equals("panel.subNavigation.items.0.url", "/admin/catalog/categories")
        .equals("panel.subNavigation.items.0.active", false)
        .equals("panel.subNavigation.items.1.active", true);
    // One navigation item stands for the cluster, and is the current one.
    let navigation = inertia.prop("panel.navigation").cloned().unwrap();
    let catalog = navigation
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["label"] == "Catalog")
        .unwrap();
    assert_eq!(catalog["url"], "/admin/catalog");
    assert_eq!(catalog["active"], true);
    assert!(
        !navigation
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == "Categories")
    );

    // Outside the cluster, there's nothing.
    app.get("/admin/categories").acting_as(&admin).await.assert_not_found();
    app.get("/admin/catalog/products")
        .acting_as(&admin)
        .await
        .assert_not_found();

    // Other pages have no sub-navigation.
    app.get("/admin/products")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("panel.subNavigation", json!(null));
}

#[laravel::test]
async fn a_record_has_its_sub_navigation(app: Application) {
    let admin = admin().await;
    let ahmed = customer("ahmed@example.com").await;
    let base = format!("/admin/customers/{ahmed}");

    app.get(&base)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("PolyPanel/ViewRecord")
        .has_count("subNavigation", 4)
        .equals("subNavigation.0.label", "View")
        .equals("subNavigation.0.url", base.as_str())
        .equals("subNavigation.0.active", true)
        .equals("subNavigation.1.url", format!("{base}/edit"))
        .equals("subNavigation.2.label", "Notes")
        .equals("subNavigation.2.icon", "chat-bubble-left-right")
        .equals("subNavigation.2.url", format!("{base}/related/notes"))
        .equals("subNavigation.3.label", "Addresses")
        .equals("subNavigation.3.url", format!("{base}/addresses"))
        // Addresses and notes share the "Contact book" tab.
        .equals("relationGroups.0.label", "Contact book")
        .equals("relationGroups.0.managers", json!(["addresses", "notes"]));

    app.get(format!("{base}/edit"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("subNavigation.0.active", false)
        .equals("subNavigation.1.active", true)
        .has_count("relationGroups", 1);

    // Products have none.
    app.get("/admin/products/1")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("subNavigation", 0);
}

#[laravel::test]
async fn related_records_have_a_page_of_their_own(app: Application) {
    let admin = admin().await;
    let ahmed = customer("ahmed@example.com").await;
    let base = format!("/admin/customers/{ahmed}");

    app.get(format!("{base}/related/notes"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("PolyPanel/ManageRelatedRecords")
        .equals("recordTitle", "Ahmed Hassan")
        .equals("relationManager.name", "notes")
        .equals("relationManager.url", format!("{base}/relations/notes"))
        .equals("relationManager.canCreate", true)
        .equals("subNavigation.2.active", true)
        .equals("subNavigation.0.active", false);

    // The page's manager lists the customer's notes.
    let notes = app
        .get(format!("{base}/relations/notes"))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    notes.assert_ok();
    assert_eq!(notes.json()["records"]["total"], 2);

    app.get(format!("{base}/related/orders"))
        .acting_as(&admin)
        .await
        .assert_not_found();
    // Staff only: others may not open the customer.
    let visitor = create!(User::factory() { email: "visitor@example.org" }).await.unwrap();
    app.get(format!("{base}/related/notes"))
        .acting_as(&visitor)
        .await
        .assert_status(403);
}

#[laravel::test]
async fn a_nested_resource_lists_only_its_parents_records(app: Application) {
    let admin = admin().await;
    let ahmed = customer("ahmed@example.com").await;
    let sara = customer("sara@example.com").await;
    let base = format!("/admin/customers/{ahmed}/addresses");

    let page = app.get(&base).acting_as(&admin).await;
    let inertia = page.assert_inertia();
    inertia
        .component("PolyPanel/ListRecords")
        .equals("records.total", 2)
        .equals("resource.url", base.as_str())
        .equals("resource.pluralLabel", "Addresses")
        // Customers / Ahmed Hassan / Addresses.
        .equals("resource.breadcrumbs.0.label", "Customers")
        .equals("resource.breadcrumbs.0.url", "/admin/customers")
        .equals("resource.breadcrumbs.1.label", "Ahmed Hassan")
        .equals("resource.breadcrumbs.1.url", format!("/admin/customers/{ahmed}"))
        // The customer's sub-navigation, with its addresses marked.
        .has_count("subNavigation", 4)
        .equals("subNavigation.3.active", true)
        .equals("subNavigation.0.url", format!("/admin/customers/{ahmed}"));
    // In the navigation, addresses are the customers'.
    let navigation = inertia.prop("panel.navigation").cloned().unwrap();
    let items = navigation.as_array().unwrap();
    assert!(
        items
            .iter()
            .any(|item| item["label"] == "Customers" && item["active"] == true)
    );
    assert!(!items.iter().any(|item| item["label"] == "Addresses"));

    app.get(format!("/admin/customers/{sara}/addresses"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("records.total", 0);

    // Only under a customer, and only one that exists.
    app.get("/admin/addresses").acting_as(&admin).await.assert_not_found();
    app.get("/admin/customers/9999/addresses")
        .acting_as(&admin)
        .await
        .assert_not_found();
    // Global search leaves addresses out: their links need a customer.
    let search = app
        .get("/admin/search?search=Home")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    assert!(!search.json().to_string().contains("Addresses"));
}

#[laravel::test]
async fn a_nested_resource_creates_edits_and_deletes_under_its_parent(app: Application) {
    let admin = admin().await;
    let ahmed = customer("ahmed@example.com").await;
    let sara = customer("sara@example.com").await;
    let base = format!("/admin/customers/{sara}/addresses");

    // A new address is Sara's, whatever the form says.
    app.post(&base)
        .acting_as(&admin)
        .json(json!({ "label": "Villa", "line": "1 Palm Road", "city": "Dubai", "customer_id": ahmed }))
        .await
        .assert_redirect_to(&base);
    app.assert_database_has("addresses", json!({ "label": "Villa", "customer_id": sara }))
        .await;
    let villa = address("Villa").await;

    app.get(format!("{base}/{villa}/edit"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("PolyPanel/EditRecord")
        .equals("recordUrl", format!("{base}/{villa}"))
        .equals("resource.breadcrumbs.1.label", "Sara Ali");
    app.put(format!("{base}/{villa}"))
        .acting_as(&admin)
        .json(json!({ "label": "Beach villa", "line": "1 Palm Road", "city": "Dubai" }))
        .await
        .assert_redirect_to(&base);
    app.assert_database_has("addresses", json!({ "id": villa, "label": "Beach villa" }))
        .await;

    // Ahmed's address isn't under Sara: not to view, edit, or delete.
    let home = address("Home").await;
    app.get(format!("{base}/{home}"))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.put(format!("{base}/{home}"))
        .acting_as(&admin)
        .json(json!({ "label": "Taken", "line": "x", "city": "y" }))
        .await
        .assert_not_found();
    app.delete(format!("{base}/{home}"))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.assert_database_has("addresses", json!({ "id": home, "label": "Home" }))
        .await;

    app.delete(format!("{base}/{villa}"))
        .acting_as(&admin)
        .await
        .assert_redirect_to(&base);
    app.assert_database_missing("addresses", json!({ "id": villa })).await;
}

#[laravel::test]
async fn a_nested_resource_follows_its_parents_policy(app: Application) {
    let ahmed = customer("ahmed@example.com").await;
    // Visitors may list customers, but not open one: nor its addresses.
    let visitor = create!(User::factory() { email: "visitor@example.org" }).await.unwrap();
    app.get("/admin/customers").acting_as(&visitor).await.assert_ok();
    app.get(format!("/admin/customers/{ahmed}/addresses"))
        .acting_as(&visitor)
        .await
        .assert_status(403);
    app.post(format!("/admin/customers/{ahmed}/addresses"))
        .acting_as(&visitor)
        .json(json!({ "label": "Sneaky", "line": "x", "city": "y" }))
        .await
        .assert_status(403);
    app.assert_database_missing("addresses", json!({ "label": "Sneaky" }))
        .await;
}
