use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

#[laravel::test]
async fn the_dashboard_has_filters_that_narrow_its_widgets(app: Application) {
    let admin = admin().await;

    let page = app.get("/admin").acting_as(&admin).await;
    page.assert_inertia()
        .equals("filters.form.fields.0.name", "from")
        .equals("filters.form.fields.0.kind", "date")
        .equals("filters.form.fields.2.name", "status")
        .equals("filters.values", json!({ "from": null, "until": null, "status": null }))
        .equals("widgets.0.id", 0)
        .equals("widgets.0.value", 5)
        .equals("widgets.0.polling", serde_json::Value::Null)
        .equals("widgets.3.label", "Customers")
        .equals("widgets.3.polling", 10);

    // A status narrows the product widgets.
    app.get("/admin?filters[status]=draft")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("filters.values.status", "draft")
        .equals("widgets.0.value", 1)
        .has_count("widgets.7.records", 1)
        .equals("widgets.7.records.0.name", "4K Monitor")
        // "Published" doesn't take the status, only the dates.
        .equals("widgets.1.value", 3);

    // A date range narrows every widget that reads it.
    let future = app.get("/admin?filters[from]=2999-01-01").acting_as(&admin).await;
    future
        .assert_inertia()
        .equals("filters.values.from", "2999-01-01")
        .equals("widgets.0.value", 0)
        .equals("widgets.1.value", 0)
        .equals("widgets.3.value", 0)
        .has_count("widgets.7.records", 0);
    let today = laravel::now().strftime("%Y-%m-%d").to_string();
    app.get(format!("/admin?filters[until]={today}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("widgets.0.value", 5);
    // A filter the dashboard doesn't have is ignored.
    app.get("/admin?filters[secret]=1")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("widgets.0.value", 5)
        .missing("filters.values.secret");
}

#[laravel::test]
async fn polling_widgets_load_one_at_a_time_with_the_filters(app: Application) {
    let admin = admin().await;

    let customers = app.get("/admin/widgets/3").acting_as(&admin).await;
    customers.assert_ok();
    let body = customers.json();
    assert_eq!(body["type"], "stat");
    assert_eq!(body["label"], "Customers");
    assert_eq!(body["value"], 7);
    assert_eq!(body["id"], 3);
    assert_eq!(body["polling"], 10);

    // A new sign-up shows on the next poll.
    laravel::db::table("customers")
        .insert(laravel::db::values! { name: "Nour", email: "nour@example.com", is_active: true, created_at: laravel::now(), updated_at: laravel::now() })
        .await
        .unwrap();
    app.get("/admin/widgets/3")
        .acting_as(&admin)
        .await
        .assert_json_path("value", 8);
    // With the dashboard's filters.
    app.get("/admin/widgets/3?filters[from]=2999-01-01")
        .acting_as(&admin)
        .await
        .assert_json_path("value", 0);
    app.get("/admin/widgets/7?filters[status]=archived")
        .acting_as(&admin)
        .await
        .assert_json_path("records.0.name", "Ergonomic Keyboard");

    app.get("/admin/widgets/99").acting_as(&admin).await.assert_not_found();
    app.get("/admin/widgets/3").await.assert_redirect_to("/admin/login");
}

#[laravel::test]
async fn plugins_add_custom_widgets_with_their_own_data(app: Application) {
    let admin = admin().await;

    let page = app.get("/admin").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let widgets = inertia.prop("widgets").unwrap().as_array().unwrap().clone();
    let goal = widgets.iter().find(|widget| widget["type"] == "custom").unwrap();
    assert_eq!(goal["type"], "custom");
    assert_eq!(goal["component"], "publishing-goal");
    assert_eq!(goal["heading"], "Publishing goal");
    assert_eq!(goal["span"], "half");
    assert_eq!(goal["polling"], 15);
    assert_eq!(goal["props"], json!({ "goal": 10, "published": 3 }));

    // Its data loads again when it polls.
    laravel::db::table("products")
        .filter(col("sku").eq("MN-003"))
        .update(laravel::db::Values::new().set("status", "published"))
        .await
        .unwrap();
    let id = goal["id"].as_u64().unwrap();
    app.get(format!("/admin/widgets/{id}"))
        .acting_as(&admin)
        .await
        .assert_json_path("props.published", 4);
}
