use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::TestResponse;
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

async fn task(title: &str) -> serde_json::Map<String, serde_json::Value> {
    laravel::db::table("tasks")
        .filter(col("title").eq(title))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0
}

async fn team(slug: &str) -> serde_json::Value {
    laravel::db::table("teams")
        .filter(col("slug").eq(slug))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .clone()
}

fn titles(response: &TestResponse) -> Vec<String> {
    let records = response.assert_inertia().prop("records").unwrap().clone();
    let mut titles: Vec<String> = records["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["title"].as_str().unwrap().to_owned())
        .collect();
    titles.sort();
    titles
}

#[laravel::test]
async fn the_panel_opens_on_the_users_first_team(app: Application) {
    let karim = member("test@example.com").await;
    let omar = member("dubai@example.com").await;

    app.get("/workspace")
        .acting_as(&karim)
        .await
        .assert_redirect_to("/workspace/cairo");
    app.get("/workspace")
        .acting_as(&omar)
        .await
        .assert_redirect_to("/workspace/dubai");

    // Someone in no team starts one.
    let stranger = create!(User::factory() { email: "stranger@example.com" })
        .await
        .unwrap();
    app.get("/workspace")
        .acting_as(&stranger)
        .await
        .assert_redirect_to("/workspace/tenants/register");
    app.get("/workspace/cairo")
        .acting_as(&stranger)
        .await
        .assert_not_found();

    // Guests log in first, at the panel's own login, which has no team in its URL.
    app.get("/workspace/cairo/tasks")
        .await
        .assert_redirect_to("/workspace/login");
    app.get("/workspace/login").await.assert_ok();
}

#[laravel::test]
async fn the_dashboard_shows_the_team_and_its_numbers(app: Application) {
    let karim = member("test@example.com").await;

    let response = app.get("/workspace/cairo").acting_as(&karim).await;
    let inertia = response.assert_inertia();
    inertia
        .component("PolyPanel/Dashboard")
        .equals("panel.brandName", "PolyPanel Workspace")
        .equals("panel.tenant.label", "Team")
        .equals("panel.tenant.name", "Cairo Store")
        .equals("panel.tenant.url", "/workspace/cairo")
        .equals("panel.tenant.tenants.0.name", "Cairo Store")
        .equals("panel.tenant.tenants.0.current", true)
        .equals("panel.tenant.tenants.1.name", "Dubai Store")
        .equals("panel.tenant.tenants.1.url", "/workspace/dubai")
        .equals("panel.tenant.tenants.1.current", false)
        .equals("panel.navigation.0.url", "/workspace/cairo/tasks")
        // The account's pages belong to no team.
        .equals("panel.account.profileUrl", "/workspace/profile")
        .equals("panel.account.logoutUrl", "/workspace/logout")
        .equals("widgets.0.value", 3)
        .equals("widgets.1.value", 2);

    app.get("/workspace/dubai")
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("panel.tenant.name", "Dubai Store")
        .equals("widgets.0.value", 2);

    // Omar sees his one team only.
    let omar = member("dubai@example.com").await;
    let page = app.get("/workspace/dubai").acting_as(&omar).await;
    assert_eq!(
        page.assert_inertia()
            .prop("panel.tenant.tenants")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    app.get("/workspace/profile").acting_as(&omar).await.assert_ok();

    // The other panels have no tenant.
    app.get("/admin")
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("panel.tenant", serde_json::Value::Null);
}

#[laravel::test]
async fn each_team_sees_only_its_own_tasks(app: Application) {
    let karim = member("test@example.com").await;
    let omar = member("dubai@example.com").await;

    let cairo = app.get("/workspace/cairo/tasks").acting_as(&karim).await;
    cairo.assert_inertia().equals("resource.url", "/workspace/cairo/tasks");
    assert_eq!(
        titles(&cairo),
        ["Photograph new monitors", "Reply to supplier", "Restock keyboards"]
    );
    let dubai = app.get("/workspace/dubai/tasks").acting_as(&omar).await;
    assert_eq!(titles(&dubai), ["Hire a cashier", "Plan the opening sale"]);

    // Not even searching reaches another team's tasks.
    let search = app
        .get("/workspace/dubai/tasks?search=keyboards")
        .acting_as(&omar)
        .await;
    assert!(titles(&search).is_empty());

    // Omar can't open Cairo, nor a Cairo task from Dubai.
    app.get("/workspace/cairo/tasks")
        .acting_as(&omar)
        .await
        .assert_not_found();
    let restock = task("Restock keyboards").await["id"].clone();
    app.get(format!("/workspace/dubai/tasks/{restock}"))
        .acting_as(&omar)
        .await
        .assert_not_found();
    app.put(format!("/workspace/dubai/tasks/{restock}"))
        .acting_as(&omar)
        .json(json!({ "title": "Mine now", "status": "done" }))
        .await
        .assert_not_found();
    app.delete(format!("/workspace/dubai/tasks/{restock}"))
        .acting_as(&omar)
        .await
        .assert_not_found();
    assert_eq!(task("Restock keyboards").await["status"], "doing");

    // Karim, in Cairo, can.
    app.get(format!("/workspace/cairo/tasks/{restock}"))
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("record.title", "Restock keyboards");
    app.put(format!("/workspace/cairo/tasks/{restock}"))
        .acting_as(&karim)
        .json(json!({ "title": "Restock keyboards", "status": "done", "due_on": "2026-12-20" }))
        .await
        .assert_redirect_to("/workspace/cairo/tasks");
    assert_eq!(task("Restock keyboards").await["status"], "done");
}

#[laravel::test]
async fn new_tasks_belong_to_the_team_in_the_url(app: Application) {
    let karim = member("test@example.com").await;

    app.post("/workspace/dubai/tasks")
        .acting_as(&karim)
        .json(json!({ "title": "Order shelves", "status": "todo" }))
        .await
        .assert_redirect_to("/workspace/dubai/tasks");
    assert_eq!(task("Order shelves").await["team_id"], team("dubai").await);

    // A team key in the input doesn't move the task to another team.
    app.post("/workspace/dubai/tasks")
        .acting_as(&karim)
        .json(json!({ "title": "Sneaky", "status": "todo", "team_id": team("cairo").await }))
        .await
        .assert_redirect_to("/workspace/dubai/tasks");
    assert_eq!(task("Sneaky").await["team_id"], team("dubai").await);
}

#[laravel::test]
async fn exports_hold_the_teams_tasks_only(app: Application) {
    let karim = member("test@example.com").await;

    let response = app.get("/workspace/dubai/tasks/export").acting_as(&karim).await;
    response.assert_ok();
    let csv = response.text();
    assert!(csv.contains("Hire a cashier"), "{csv}");
    assert!(!csv.contains("Restock keyboards"), "{csv}");
}

#[laravel::test]
async fn queued_exports_run_for_the_team_they_started_in(app: Application) {
    laravel::storage::fake("local").unwrap();
    let karim = member("test@example.com").await;

    // Cairo has more tasks than the table exports at once.
    app.get("/workspace/cairo/tasks/export")
        .acting_as(&karim)
        .header("Referer", "/workspace/cairo/tasks")
        .await
        .assert_redirect_to("/workspace/cairo/tasks");
    let list = app.get("/workspace/cairo/notifications").acting_as(&karim).await.json();
    let item = &list["notifications"][0];
    assert_eq!(item["title"], "Export completed");
    let url = item["actions"][0]["url"].as_str().unwrap().to_owned();
    assert!(url.starts_with("/workspace/cairo/exports/"), "{url}");
    let csv = app.get(&url).acting_as(&karim).await.text();
    assert!(csv.contains("Restock keyboards"), "{csv}");
    assert!(!csv.contains("Hire a cashier"), "{csv}");
}
