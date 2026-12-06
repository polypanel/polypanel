use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_plugin_brings_its_own_table_and_routes(app: Application) {
    // Its migration ran with the application's.
    assert_eq!(laravel::db::table("store_settings").count().await.unwrap(), 0);

    // Anyone asks whether the store is open, at the plugin's public route.
    app.get("/admin/store-tools/status")
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({ "open": true }));

    // Changing it is behind the panel's login, and the plugin's own check.
    app.post("/admin/store-tools/status")
        .json(json!({ "open": false }))
        .await
        .assert_status(401);
    let shopper = create!(User::factory() { email: "shopper@shop.test" }).await.unwrap();
    app.post("/admin/store-tools/status")
        .acting_as(&shopper)
        .json(json!({ "open": false }))
        .await
        .assert_forbidden();

    let staff = create!(User::factory() { email: "agent@example.com" }).await.unwrap();
    app.post("/admin/store-tools/status")
        .acting_as(&staff)
        .json(json!({ "open": false }))
        .await
        .assert_ok()
        .assert_json(json!({ "open": false }));
    app.get("/admin/store-tools/status")
        .await
        .assert_json(json!({ "open": false }));

    // Only the panels that took the plugin serve its routes.
    let member = User::query()
        .filter(User::email.eq("test@example.com"))
        .first()
        .await
        .unwrap()
        .unwrap();
    app.get("/workspace/cairo/store-tools/status")
        .acting_as(&member)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn a_plugin_can_theme_a_panel(app: Application) {
    let karim = create!(User::factory() { email: "karim@example.com" }).await.unwrap();
    laravel::db::table("team_user")
        .insert(laravel::db::values! { team_id: 1, user_id: karim.id })
        .await
        .unwrap();

    // The workspace panel takes its colors, font, and stylesheet from `WorkspaceThemePlugin`.
    let page = app.get("/workspace/cairo").acting_as(&karim).await;
    page.assert_inertia()
        .equals("panel.primaryColor", "#0f766e")
        .equals("panel.theme.font.family", "Cairo")
        .equals(
            "panel.theme.font.url",
            "https://fonts.bunny.net/css?family=cairo:400,500,600,700&display=swap",
        )
        .equals("panel.theme.stylesheets", json!(["/css/workspace.css"]))
        .equals("panel.theme.variables", json!({ "--radius-xl": "1rem" }));

    // The pages guests see too.
    app.get("/workspace/login")
        .await
        .assert_inertia()
        .equals("panel.theme.font.family", "Cairo")
        .equals("panel.primaryColor", "#0f766e");

    // A panel without a theme has none.
    app.get("/admin")
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("panel.theme.font", serde_json::Value::Null)
        .equals("panel.theme.stylesheets", json!([]))
        .equals("panel.theme.variables", json!({}));
}
