//! Registering teams, editing the current one, teams on their own domains, and billing.

use app::models::User;
use laravel::db::{Values, col};
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::record::Record;

async fn member(email: &str) -> User {
    User::query()
        .filter(User::email.eq(email))
        .first()
        .await
        .unwrap()
        .unwrap()
}

async fn team(slug: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    laravel::db::table("teams")
        .filter(col("slug").eq(slug))
        .first::<Record>()
        .await
        .unwrap()
        .map(|row| row.0)
}

async fn set_team(slug: &str, column: &str, value: &str) {
    laravel::db::table("teams")
        .filter(col("slug").eq(slug))
        .update(Values::new().set(column, value.to_owned()))
        .await
        .unwrap();
}

#[laravel::test]
async fn registering_a_team_makes_its_creator_a_member(app: Application) {
    let stranger = create!(User::factory() { email: "stranger@example.com" })
        .await
        .unwrap();
    app.get("/workspace")
        .acting_as(&stranger)
        .await
        .assert_redirect_to("/workspace/tenants/register");
    app.get("/workspace/tenants/register")
        .acting_as(&stranger)
        .await
        .assert_inertia()
        .component("PolyPanel/RegisterTenant")
        .equals("label", "Team")
        .equals("url", "/workspace/tenants/register")
        // With no team yet, there is nowhere to go back to.
        .equals("cancelUrl", serde_json::Value::Null);

    // An empty slug is made from the name.
    app.post("/workspace/tenants/register")
        .acting_as(&stranger)
        .json(json!({ "name": "Alexandria Store", "slug": "" }))
        .await
        .assert_redirect_to("/workspace/alexandria-store");
    let created = team("alexandria-store").await.unwrap();
    assert_eq!(created["name"], "Alexandria Store");
    assert!(!created["created_at"].is_null());
    assert!(
        laravel::db::table("team_user")
            .filter(col("team_id").eq(created["id"].as_i64().unwrap()))
            .filter(col("user_id").eq(stranger.id))
            .exists()
            .await
            .unwrap()
    );

    // The creator is in, alone: the team's page opens for them and no one else.
    app.get("/workspace/alexandria-store")
        .acting_as(&stranger)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("panel.tenant.name", "Alexandria Store");
    app.get("/workspace/alexandria-store")
        .acting_as(&member("dubai@example.com").await)
        .await
        .assert_not_found();
    app.get("/workspace")
        .acting_as(&stranger)
        .await
        .assert_redirect_to("/workspace/alexandria-store");
    app.get("/workspace/tenants/register")
        .acting_as(&stranger)
        .await
        .assert_inertia()
        .equals("cancelUrl", "/workspace");

    // Guests can't register teams.
    app.get("/workspace/tenants/register")
        .await
        .assert_redirect_to("/workspace/login");
}

#[laravel::test]
async fn team_names_and_slugs_are_checked(app: Application) {
    let karim = member("test@example.com").await;
    let register = |body: serde_json::Value| app.post("/workspace/tenants/register").acting_as(&karim).json(body);
    register(json!({ "name": "", "slug": "new" }))
        .await
        .assert_status(422)
        .assert_invalid(&["name"]);
    // Taken, reserved, or not made of lowercase letters, numbers, and dashes.
    for slug in ["cairo", "tenants", "profile", "login", "Big Team", "café"] {
        register(json!({ "name": "Another team", "slug": slug }))
            .await
            .assert_status(422)
            .assert_invalid(&["slug"]);
    }
    assert_eq!(laravel::db::table("teams").count().await.unwrap(), 2);
}

#[laravel::test]
async fn members_edit_the_current_team(app: Application) {
    let karim = member("test@example.com").await;
    let omar = member("dubai@example.com").await;

    let page = app.get("/workspace/cairo/tenant-profile").acting_as(&karim).await;
    page.assert_inertia()
        .component("PolyPanel/EditTenantProfile")
        .equals("tenant", json!({ "name": "Cairo Store", "slug": "cairo" }))
        .equals("url", "/workspace/cairo/tenant-profile")
        .equals("panel.tenant.profileUrl", "/workspace/cairo/tenant-profile")
        .equals("panel.tenant.registerUrl", "/workspace/tenants/register")
        .equals("panel.tenant.billingUrl", "https://billing.example.com/teams/cairo");
    // Only the team's members can.
    app.get("/workspace/cairo/tenant-profile")
        .acting_as(&omar)
        .await
        .assert_not_found();
    app.put("/workspace/cairo/tenant-profile")
        .acting_as(&omar)
        .json(json!({ "name": "Taken over", "slug": "cairo" }))
        .await
        .assert_not_found();

    // Another team's slug is taken; its own is fine.
    app.put("/workspace/cairo/tenant-profile")
        .acting_as(&karim)
        .json(json!({ "name": "Cairo", "slug": "dubai" }))
        .await
        .assert_status(422)
        .assert_invalid(&["slug"]);
    app.put("/workspace/cairo/tenant-profile")
        .acting_as(&karim)
        .json(json!({ "name": "Cairo Branch", "slug": "cairo" }))
        .await
        .assert_redirect_to("/workspace/cairo/tenant-profile");
    assert_eq!(team("cairo").await.unwrap()["name"], "Cairo Branch");

    // A new slug moves the team's URLs.
    app.put("/workspace/cairo/tenant-profile")
        .acting_as(&karim)
        .json(json!({ "name": "Cairo Branch", "slug": "cairo-branch" }))
        .await
        .assert_redirect_to("/workspace/cairo-branch/tenant-profile");
    app.get("/workspace/cairo-branch/tasks")
        .acting_as(&karim)
        .await
        .assert_ok();
    app.get("/workspace/cairo/tasks")
        .acting_as(&karim)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn teams_on_their_own_domain_are_only_served_there(app: Application) {
    let karim = member("test@example.com").await;
    set_team("cairo", "domain", "cairo.test").await;

    // On its domain, the team opens, and the panel's path goes to it.
    app.get("http://cairo.test/workspace/cairo/tasks")
        .acting_as(&karim)
        .await
        .assert_ok();
    app.get("http://cairo.test/workspace")
        .acting_as(&karim)
        .await
        .assert_redirect_to("/workspace/cairo");

    // Anywhere else it is not found, and the panel opens on a team without a domain.
    app.get("/workspace/cairo/tasks")
        .acting_as(&karim)
        .await
        .assert_not_found();
    app.get("http://dubai.test/workspace/cairo")
        .acting_as(&karim)
        .await
        .assert_not_found();
    app.get("/workspace")
        .acting_as(&karim)
        .await
        .assert_redirect_to("/workspace/dubai");

    // Another team can't be reached through the domain.
    app.get("http://cairo.test/workspace/dubai/tasks")
        .acting_as(&karim)
        .await
        .assert_not_found();
    app.get("/workspace/dubai/tasks").acting_as(&karim).await.assert_ok();

    // The team menu links to the team on its domain.
    let page = app.get("/workspace/dubai").acting_as(&karim).await;
    page.assert_inertia()
        .equals("panel.tenant.tenants.0.url", "//cairo.test/workspace/cairo")
        .equals("panel.tenant.tenants.1.url", "/workspace/dubai");

    // A user whose only team has a domain is sent there.
    let omar = member("dubai@example.com").await;
    set_team("dubai", "domain", "dubai.test").await;
    app.get("/workspace")
        .acting_as(&omar)
        .await
        .assert_redirect_to("http://dubai.test/workspace/dubai");
}

#[laravel::test]
async fn teams_without_a_subscription_go_to_billing(app: Application) {
    let karim = member("test@example.com").await;
    set_team("dubai", "plan", "expired").await;

    app.get("/workspace/dubai/tasks")
        .acting_as(&karim)
        .await
        .assert_redirect_to("https://billing.example.com/teams/dubai");
    app.get("/workspace/dubai/widgets/0")
        .acting_as(&karim)
        .header("Accept", "application/json")
        .await
        .assert_status(402);
    // Other teams carry on.
    app.get("/workspace/cairo/tasks").acting_as(&karim).await.assert_ok();
}
