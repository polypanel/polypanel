use app::models::User;
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::notifications::{Notification, NotificationAction};
use polypanel::record::Record;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

async fn notifications_of(user: u64) -> Vec<serde_json::Map<String, serde_json::Value>> {
    laravel::db::table("notifications")
        .filter(col("notifiable_id").eq(user as i64))
        .get::<Record>()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.0)
        .collect()
}

#[laravel::test]
async fn the_bell_lists_a_users_notifications_newest_first(app: Application) {
    let admin = admin().await;

    // The top bar's bell starts with the unread count.
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("panel.notifications.url", "/admin/notifications")
        .equals("panel.notifications.unread", 0)
        .equals("panel.notifications.polling", 30);

    Notification::make()
        .title("Low stock")
        .body("Ergonomic Keyboard")
        .warning()
        .send_to(admin.id)
        .await
        .unwrap();
    app.travel(std::time::Duration::from_secs(5));
    Notification::make()
        .title("Product published")
        .success()
        .actions([
            NotificationAction::make("view")
                .label("View")
                .url("/admin/products/1")
                .mark_as_read(),
            NotificationAction::make("site").url("/").open_url_in_new_tab().button(),
        ])
        .send_to(admin.id)
        .await
        .unwrap();
    // Someone else's.
    let other = create!(User::factory() { email: "other@example.com" }).await.unwrap();
    Notification::make().title("Not yours").send_to(other.id).await.unwrap();

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("panel.notifications.unread", 2);

    let list = app.get("/admin/notifications").acting_as(&admin).await;
    list.assert_ok();
    let body = list.json();
    assert_eq!(body["unread"], 2);
    assert_eq!(body["hasMore"], false);
    let items = body["notifications"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["title"], "Product published");
    assert_eq!(items[0]["icon"], "check-circle");
    assert_eq!(items[0]["color"], "success");
    assert_eq!(items[0]["read"], false);
    assert_eq!(
        items[0]["actions"],
        json!([
            { "name": "view", "label": "View", "url": "/admin/products/1", "markAsRead": true },
            { "name": "site", "url": "/", "newTab": true, "button": true },
        ])
    );
    assert_eq!(items[1]["title"], "Low stock");
    assert_eq!(items[1]["body"], "Ergonomic Keyboard");
    assert_eq!(items[1]["color"], "warning");
    assert!(items[1]["createdAt"].is_string());

    // Saved the way Laravel saves them.
    let rows = notifications_of(admin.id).await;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["notifiable_type"], "users");
    assert_eq!(rows[0]["type"], "polypanel");
    assert_eq!(rows[0]["id"].as_str().unwrap().len(), 36);
}

#[laravel::test]
async fn notifications_are_read_unread_and_deleted_by_their_owner_only(app: Application) {
    let admin = admin().await;
    for title in ["One", "Two", "Three"] {
        Notification::make().title(title).send_to(admin.id).await.unwrap();
    }
    let ids: Vec<String> = notifications_of(admin.id)
        .await
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned())
        .collect();

    let read = app
        .post(format!("/admin/notifications/{}/read", ids[0]))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    read.assert_ok();
    assert_eq!(read.json()["unread"], 2);
    let row = &notifications_of(admin.id).await[0];
    assert!(!row["read_at"].is_null());

    let unread = app
        .post(format!("/admin/notifications/{}/unread", ids[0]))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    assert_eq!(unread.json()["unread"], 3);

    let deleted = app
        .delete(format!("/admin/notifications/{}", ids[1]))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    deleted.assert_ok();
    assert_eq!(deleted.json()["unread"], 2);
    app.assert_database_missing("notifications", json!({ "id": ids[1] }))
        .await;

    // Nobody else can touch them.
    let other = create!(User::factory() { email: "other@example.com" }).await.unwrap();
    app.post(format!("/admin/notifications/{}/read", ids[0]))
        .acting_as(&other)
        .header("Accept", "application/json")
        .await
        .assert_not_found();
    app.delete(format!("/admin/notifications/{}", ids[0]))
        .acting_as(&other)
        .header("Accept", "application/json")
        .await
        .assert_not_found();
    app.post("/admin/notifications/read-all")
        .acting_as(&other)
        .header("Accept", "application/json")
        .await
        .assert_ok();
    app.delete("/admin/notifications")
        .acting_as(&other)
        .header("Accept", "application/json")
        .await
        .assert_ok();
    assert_eq!(notifications_of(admin.id).await.len(), 2);
    app.get("/admin/notifications/unread")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("unread", 2);
    // Guests are sent to log in.
    app.get("/admin/notifications").await.assert_redirect_to("/admin/login");

    // Everything at once.
    let all = app
        .post("/admin/notifications/read-all")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await;
    assert_eq!(all.json()["unread"], 0);
    assert!(
        notifications_of(admin.id)
            .await
            .iter()
            .all(|row| !row["read_at"].is_null())
    );
    app.delete("/admin/notifications")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await
        .assert_ok();
    assert!(notifications_of(admin.id).await.is_empty());
}

#[laravel::test]
async fn the_bell_loads_notifications_a_page_at_a_time(app: Application) {
    let admin = admin().await;
    let notification = Notification::make().title("Restocked");
    notification
        .send_to_many(std::iter::repeat_n(admin.id, 25))
        .await
        .unwrap();
    let first = app.get("/admin/notifications").acting_as(&admin).await.json();
    assert_eq!(first["notifications"].as_array().unwrap().len(), 20);
    assert_eq!(first["hasMore"], true);
    assert_eq!(first["unread"], 25);
    let second = app.get("/admin/notifications?page=2").acting_as(&admin).await.json();
    assert_eq!(second["notifications"].as_array().unwrap().len(), 5);
    assert_eq!(second["hasMore"], false);
}

#[laravel::test]
async fn the_apps_notifications_reach_the_bell_through_the_database_channel(app: Application) {
    let admin = admin().await;
    let shopper = create!(User::factory() { email: "shopper@shop.test" }).await.unwrap();

    // A new customer notifies each staff member, through `#[via(Database)]`.
    app.post("/admin/customers")
        .acting_as(&admin)
        .json(json!({ "name": "Mona", "email": "mona@example.com", "country": "EG", "is_active": true }))
        .await
        .assert_redirect_to("/admin/customers");
    let customer = laravel::db::table("customers")
        .filter(col("email").eq("mona@example.com"))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .clone();
    let list = app.get("/admin/notifications").acting_as(&admin).await.json();
    let item = &list["notifications"][0];
    assert_eq!(item["title"], "New customer");
    assert_eq!(item["body"], "Mona");
    assert_eq!(item["icon"], "user-plus");
    assert_eq!(item["actions"][0]["url"], format!("/admin/customers/{customer}"));
    // The seeded staff user too, but not a shopper.
    let staff = laravel::db::table("users")
        .filter(col("email").eq("test@example.com"))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .as_u64()
        .unwrap();
    assert!(
        notifications_of(staff)
            .await
            .iter()
            .any(|row| row["data"].as_str().unwrap().contains("Mona"))
    );
    assert!(notifications_of(shopper.id).await.is_empty());

    // Publishing a product leaves a note for whoever published it.
    let monitor = laravel::db::table("products")
        .filter(col("sku").eq("MN-003"))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .clone();
    app.post("/admin/products/actions/record/publish")
        .acting_as(&admin)
        .json(json!({ "_record": monitor }))
        .await
        .assert_redirect();
    let list = app.get("/admin/notifications").acting_as(&admin).await.json();
    let item = &list["notifications"][0];
    assert_eq!(item["title"], "Product published");
    assert_eq!(item["body"], "4K Monitor");
    assert_eq!(item["actions"][0]["url"], format!("/admin/products/{monitor}"));
    assert_eq!(item["actions"][1]["newTab"], true);
}
