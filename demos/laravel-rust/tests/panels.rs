use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::Panels;

/// A staff member, with the authenticator app the support panel requires; and its secret.
async fn staff_with_secret() -> (User, String) {
    let staff = create!(User::factory() { email: "agent@example.com" }).await.unwrap();
    let secret = polypanel::mfa::generate_secret();
    laravel::db::table("users")
        .filter(laravel::db::col("id").eq(staff.id))
        .update(laravel::db::Values::new().set(
            polypanel::mfa::SECRET_COLUMN,
            laravel::crypt::encrypt_string(&secret).unwrap(),
        ))
        .await
        .unwrap();
    (staff, secret)
}

async fn staff() -> User {
    staff_with_secret().await.0
}

#[laravel::test]
async fn one_application_serves_two_panels_with_their_own_resources(app: Application) {
    let staff = staff().await;

    let support = app.get("/support").acting_as(&staff).await;
    let inertia = support.assert_inertia();
    inertia
        .component("PolyPanel/Dashboard")
        .equals("panel.brandName", "PolyPanel Support")
        .equals("panel.primaryColor", "sky")
        .equals("panel.notifications.url", "/support/notifications")
        .equals("panel.account.logoutUrl", "/support/logout")
        .equals("widgets.0.label", "Customers")
        .equals("widgets.1.label", "Active customers");
    let navigation: Vec<String> = inertia
        .prop("panel.navigation")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["label"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(navigation, ["Customers", "Admin panel"]);

    // The support panel has customers only; the admin panel still has everything.
    app.get("/support/customers")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .equals("resource.url", "/support/customers");
    app.get("/support/products").acting_as(&staff).await.assert_not_found();
    app.get("/admin/products")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .equals("panel.brandName", "PolyPanel Store")
        .equals("resource.url", "/admin/products");

    // Saving goes back to the panel it came from.
    app.post("/support/customers")
        .acting_as(&staff)
        .json(json!({ "name": "Nour", "email": "nour@example.com", "country": "EG", "is_active": true }))
        .await
        .assert_redirect_to("/support/customers");

    // Both panels, by path and by id.
    let panels = laravel::resolve::<Panels>().await.unwrap();
    assert_eq!(panels.all().len(), 3);
    assert_eq!(panels.for_path("/support/customers").unwrap().id(), "support");
    assert_eq!(panels.for_path("/admin").unwrap().id(), "admin");
    assert!(panels.for_path("/supporting").is_none());
    assert_eq!(panels.get("support").unwrap().path(), "/support");
}

#[laravel::test]
async fn a_panel_turns_away_users_it_doesnt_accept(app: Application) {
    let shopper = create!(User::factory() { email: "shopper@shop.test" }).await.unwrap();

    // A shopper may use the admin panel's pages that allow them, but not the support panel.
    app.get("/admin").acting_as(&shopper).await.assert_ok();
    app.get("/support").acting_as(&shopper).await.assert_forbidden();
    app.get("/support/customers")
        .acting_as(&shopper)
        .await
        .assert_forbidden();
    app.get("/support/notifications")
        .acting_as(&shopper)
        .header("Accept", "application/json")
        .await
        .assert_forbidden();

    // Nor log in to it.
    let visit = app.get("/support/login").await;
    visit.assert_inertia().equals("panel.brandName", "PolyPanel Support");
    app.post("/support/login")
        .from("/support/login")
        .with_cookies_from(&visit)
        .json(json!({ "email": shopper.email, "password": "password" }))
        .header("X-Inertia", "true")
        .header("Accept", "text/html, application/xhtml+xml")
        .await
        .assert_redirect_back_with_errors(&["email"]);

    // Staff log in to it with their password and a code, and land on its dashboard.
    let (staff, secret) = staff_with_secret().await;
    let password = app
        .post("/support/login")
        .with_cookies_from(&visit)
        .json(json!({ "email": staff.email, "password": "password" }))
        .await;
    password.assert_redirect_to("/support/login/challenge");
    let login = app
        .post("/support/login/challenge")
        .with_cookies_from(&password)
        .json(json!({ "code": polypanel::mfa::current_code(&secret) }))
        .await;
    login.assert_redirect_to("/support");
    app.get("/support").with_cookies_from(&login).await.assert_ok();
    // Guests go to the support panel's own login.
    app.get("/support/customers").await.assert_redirect_to("/support/login");
}

#[laravel::test]
async fn queued_work_reports_back_to_the_panel_it_started_in(app: Application) {
    laravel::storage::fake("local").unwrap();
    let staff = staff().await;

    // The customers table queues its exports, in either panel.
    app.get("/support/customers/export")
        .acting_as(&staff)
        .header("Referer", "/support/customers")
        .await
        .assert_redirect_to("/support/customers");
    let list = app.get("/support/notifications").acting_as(&staff).await.json();
    let item = &list["notifications"][0];
    assert_eq!(item["title"], "Export completed");
    let url = item["actions"][0]["url"].as_str().unwrap().to_owned();
    assert!(url.starts_with("/support/exports/"), "{url}");
    app.get(&url).acting_as(&staff).await.assert_ok();
}
