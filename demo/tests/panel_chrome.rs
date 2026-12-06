//! The panel's chrome: its logo and favicon, the collapsible sidebar, top navigation, user menu
//! items, and navigation badges.

use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

async fn member(email: &str) -> User {
    User::query()
        .filter(User::email.eq(email))
        .first()
        .await
        .unwrap()
        .unwrap()
}

/// The navigation item labelled `label`.
fn item<'a>(navigation: &'a serde_json::Value, label: &str) -> &'a serde_json::Value {
    navigation
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["label"] == label)
        .unwrap_or_else(|| panic!("no navigation item {label}"))
}

#[laravel::test]
async fn pages_carry_the_logo_favicon_and_layout(app: Application) {
    let admin = admin().await;
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("panel.brand.logo", "/images/logo.svg")
        .equals("panel.brand.darkLogo", "/images/logo-dark.svg")
        .equals("panel.brand.logoHeight", "2rem")
        .equals("panel.brand.favicon", "/favicon.svg")
        .equals("panel.layout.sidebarCollapsible", true)
        .equals("panel.layout.topNavigation", false);

    // Guests see the logo too.
    app.get("/admin/login")
        .await
        .assert_inertia()
        .equals("panel.brand.logo", "/images/logo.svg")
        .equals("panel.brand.favicon", "/favicon.svg");

    // A panel without a logo sends none, and the workspace keeps its navigation on top.
    let karim = member("test@example.com").await;
    app.get("/workspace/cairo")
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("panel.brand.logo", json!(null))
        .equals("panel.layout.topNavigation", true);
}

#[laravel::test]
async fn the_user_menu_has_the_panels_own_items(app: Application) {
    let admin = admin().await;
    app.get("/admin/products")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("panel.account.items", 2)
        // A page of the panel, under its path, then a link out, in a new tab.
        .equals("panel.account.items.0.label", "Reports")
        .equals("panel.account.items.0.url", "/admin/reports")
        .equals("panel.account.items.0.external", false)
        .equals("panel.account.items.1.label", "Documentation")
        .equals("panel.account.items.1.external", true)
        .equals("panel.account.items.1.newTab", true);
}

#[laravel::test]
async fn the_navigation_badge_counts_drafts(app: Application) {
    let admin = admin().await;
    let drafts = laravel::db::table("products")
        .filter(col("status").eq("draft"))
        .count()
        .await
        .unwrap();
    assert!(drafts > 0, "the seeders make drafts");

    let page = app.get("/admin").acting_as(&admin).await;
    let navigation = page.assert_inertia().prop("panel.navigation").cloned().unwrap();
    let badge = &item(&navigation, "Products")["badge"];
    assert_eq!(badge["text"], drafts.to_string());
    assert_eq!(badge["color"], "warning");
    assert_eq!(badge["tooltip"], "Drafts");
    // Resources without a badge send none.
    assert_eq!(item(&navigation, "Catalog")["badge"], json!(null));

    // Publishing every draft takes the badge away.
    laravel::db::table("products")
        .filter(col("status").eq("draft"))
        .update(laravel::db::Values::new().set("status", "published"))
        .await
        .unwrap();
    let page = app.get("/admin").acting_as(&admin).await;
    let navigation = page.assert_inertia().prop("panel.navigation").cloned().unwrap();
    assert_eq!(item(&navigation, "Products")["badge"], json!(null));
}

#[laravel::test]
async fn badge_queries_leave_out_trashed_records(app: Application) {
    let admin = admin().await;
    let customers = app::admin::CustomerResource;
    let before = polypanel::resource::query(&customers).count().await.unwrap();

    let customer = laravel::db::table("customers")
        .first::<polypanel::record::Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .clone();
    // Only inactive customers can be deleted.
    laravel::db::table("customers")
        .filter(col("id").eq(customer.clone()))
        .update(laravel::db::Values::new().set("is_active", false))
        .await
        .unwrap();
    app.delete(format!("/admin/customers/{customer}"))
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(
        polypanel::resource::query(&customers).count().await.unwrap(),
        before - 1
    );
}
