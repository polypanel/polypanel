use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

async fn customer(name: &str) -> i64 {
    laravel::db::table("customers")
        .filter(laravel::db::col("name").eq(name))
        .value("id")
        .await
        .unwrap()
        .unwrap()
}

#[laravel::test]
async fn the_form_describes_its_steps(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/customers/create").acting_as(&admin).await;
    page.assert_inertia()
        .equals("form.fields.0.kind", "wizard")
        .equals("form.fields.0.schema.0.kind", "step")
        .equals("form.fields.0.schema.0.name", "profile")
        .equals("form.fields.0.schema.0.label", "Profile")
        .equals("form.fields.0.schema.0.description", "Who the customer is")
        .equals("form.fields.0.schema.0.icon", "user-circle")
        .equals("form.fields.0.schema.0.schema.0.name", "name")
        .equals("form.fields.0.schema.1.name", "address")
        .equals("form.fields.0.schema.1.schema.0.name", "country");
}

#[laravel::test]
async fn each_step_is_checked_without_saving(app: Application) {
    let admin = admin().await;
    let check = |body: serde_json::Value| {
        app.post("/admin/customers")
            .acting_as(&admin)
            .header("Accept", "application/json")
            .json(body)
    };

    // The first step's fields only: the city of the second step isn't checked yet.
    let response = check(json!({ "_step": "profile", "name": "", "email": "nope", "city": "nowhere" })).await;
    response.assert_invalid(&["name", "email"]);
    assert!(response.json()["errors"].get("city").is_none());

    // Unique rules run too.
    check(json!({ "_step": "profile", "name": "Mona", "email": "sara@example.com" }))
        .await
        .assert_invalid(&["email"]);

    // A valid step answers 204, and nothing is saved.
    check(json!({ "_step": "profile", "name": "Mona", "email": "mona@example.com", "city": "nowhere" }))
        .await
        .assert_status(204);
    app.assert_database_missing("customers", json!({ "email": "mona@example.com" }))
        .await;

    // The last step checks every step up to it.
    check(json!({ "_step": "address", "name": "", "email": "mona@example.com", "country": "EG", "city": "riyadh" }))
        .await
        .assert_invalid(&["name", "city"]);

    // A step the form doesn't have.
    check(json!({ "_step": "payment", "name": "Mona" }))
        .await
        .assert_not_found();

    // Without `_step`, the form saves as usual.
    app.post("/admin/customers")
        .acting_as(&admin)
        .json(
            json!({ "name": "Mona", "email": "mona@example.com", "country": "EG", "city": "cairo", "is_active": true }),
        )
        .await
        .assert_redirect_to("/admin/customers");
    app.assert_database_has("customers", json!({ "email": "mona@example.com", "city": "cairo" }))
        .await;
}

#[laravel::test]
async fn steps_are_checked_on_edit_pages_and_for_the_right_users(app: Application) {
    let admin = admin().await;
    let sara = customer("Sara Ali").await;

    // Unique rules ignore the record being edited.
    app.put(format!("/admin/customers/{sara}"))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({ "_step": "profile", "name": "Sara Ali", "email": "sara@example.com" }))
        .await
        .assert_status(204);

    // Guests can't check steps.
    app.post("/admin/customers")
        .header("Accept", "application/json")
        .json(json!({ "_step": "profile", "name": "Mona" }))
        .await
        .assert_status(401);
}

#[laravel::test]
async fn actions_check_their_steps_then_run(app: Application) {
    let admin = admin().await;
    let url = "/admin/products/actions/header/quick_add";
    let send = |body: serde_json::Value| {
        app.post(url)
            .acting_as(&admin)
            .header("Accept", "application/json")
            .json(body)
    };

    send(json!({ "_step": "product", "name": "Desk Mat", "sku": "KB-001" }))
        .await
        .assert_invalid(&["sku"]);
    send(json!({ "_step": "product", "name": "Desk Mat", "sku": "DM-001" }))
        .await
        .assert_status(204);
    send(json!({ "_step": "stock", "name": "Desk Mat", "sku": "DM-001", "price": -1, "stock": "" }))
        .await
        .assert_invalid(&["price", "stock"]);
    app.assert_database_missing("products", json!({ "sku": "DM-001" }))
        .await;

    app.post(url)
        .acting_as(&admin)
        .json(json!({ "name": "Desk Mat", "sku": "DM-001", "price": 19.5, "stock": 30 }))
        .await
        .assert_redirect();
    app.assert_database_has(
        "products",
        json!({ "sku": "DM-001", "name": "Desk Mat", "price": 19.5, "stock": 30, "status": "draft" }),
    )
    .await;
}

#[laravel::test]
async fn view_pages_show_the_steps_as_sections(app: Application) {
    let admin = admin().await;
    let sara = customer("Sara Ali").await;
    let page = app.get(format!("/admin/customers/{sara}")).acting_as(&admin).await;
    page.assert_inertia()
        .equals("infolist.fields.0.kind", "grid")
        .equals("infolist.fields.0.schema.0.kind", "section")
        .equals("infolist.fields.0.schema.0.label", "Profile")
        .equals("infolist.fields.0.schema.1.label", "Address")
        .equals("infolist.fields.0.schema.0.schema.0.kind", "entry");
}
