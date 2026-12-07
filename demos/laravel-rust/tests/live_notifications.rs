//! Notifications pushed to open pages over a server-sent event stream, as they are saved.

use std::time::Duration;

use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use polypanel::notifications::Notification;
use serde_json::Value;

async fn user(email: &str) -> User {
    create!(User::factory() { email: email }).await.unwrap()
}

/// The stream's events, as their names and data.
fn events(body: &str) -> Vec<(String, Value)> {
    body.split("\n\n")
        .filter_map(|block| {
            let mut name = None;
            let mut data = String::new();
            for line in block.lines() {
                if let Some(value) = line.strip_prefix("event:") {
                    name = Some(value.trim().to_owned());
                } else if let Some(value) = line.strip_prefix("data:") {
                    data.push_str(value.trim_start());
                }
            }
            Some((name?, serde_json::from_str(&data).ok()?))
        })
        .collect()
}

fn titles(events: &[(String, Value)]) -> Vec<String> {
    events
        .iter()
        .filter(|(name, _)| name == "notification")
        .map(|(_, data)| data["notification"]["title"].as_str().unwrap().to_owned())
        .collect()
}

async fn wait(milliseconds: u64) {
    tokio::time::sleep(Duration::from_millis(milliseconds)).await;
}

#[laravel::test]
async fn new_notifications_reach_the_open_stream_of_their_user_only(app: Application) {
    let admin = user("admin@example.com").await;
    let other = user("other@example.com").await;
    Notification::make().title("Before").send_to(admin.id).await.unwrap();

    let (stream, other_stream, ()) = tokio::join!(
        async { app.get("/admin/notifications/stream").acting_as(&admin).await },
        async { app.get("/admin/notifications/stream").acting_as(&other).await },
        async {
            wait(300).await;
            // A queued export's job saves a notification for the user who started it.
            app.get("/admin/customers/export")
                .acting_as(&admin)
                .await
                .assert_redirect();
            Notification::make().title("Hello").send_to(admin.id).await.unwrap();
            Notification::make()
                .title("Just for you")
                .send_to(other.id)
                .await
                .unwrap();
            wait(300).await;
            // The streams end after a few minutes, at their next check.
            app.travel(10.minutes());
        },
    );

    stream.assert_ok().assert_header("content-type", "text/event-stream");
    let events = events(&stream.text());
    // The badge's count first, then each new notification with the count, in order. The one
    // saved before the stream opened isn't sent again.
    assert_eq!(events[0], ("unread".to_owned(), json!({ "unread": 1 })));
    assert_eq!(titles(&events), ["Export completed", "Hello"]);
    let last = events.iter().rfind(|(name, _)| name == "notification").unwrap();
    assert_eq!(last.1["unread"], 3);
    assert_eq!(last.1["notification"]["read"], false);
    assert!(last.1["notification"]["id"].is_string());

    // The other user's stream only carries their own.
    let events = self::events(&other_stream.text());
    assert_eq!(events[0], ("unread".to_owned(), json!({ "unread": 0 })));
    assert_eq!(titles(&events), ["Just for you"]);
}

#[laravel::test]
async fn the_stream_follows_the_badge_when_notifications_are_read(app: Application) {
    let admin = user("admin@example.com").await;
    Notification::make().title("One").send_to(admin.id).await.unwrap();
    Notification::make().title("Two").send_to(admin.id).await.unwrap();

    let (stream, ()) = tokio::join!(
        async { app.get("/admin/notifications/stream").acting_as(&admin).await },
        async {
            wait(300).await;
            // Read in another tab.
            app.post("/admin/notifications/read-all")
                .acting_as(&admin)
                .header("Accept", "application/json")
                .await
                .assert_ok();
            // Its next check sees the change.
            wait(2500).await;
            app.travel(10.minutes());
        },
    );
    let events = events(&stream.text());
    assert_eq!(
        events,
        [
            ("unread".to_owned(), json!({ "unread": 2 })),
            ("unread".to_owned(), json!({ "unread": 0 })),
        ]
    );
}

#[laravel::test]
async fn panels_without_broadcasting_keep_polling(app: Application) {
    let admin = user("admin@example.com").await;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("panel.notifications.stream", "/admin/notifications/stream")
        .equals("panel.notifications.polling", 30);

    // The workspace panel has the bell without broadcasting: it polls, and has no stream.
    let karim = User::query()
        .filter(User::email.eq("test@example.com"))
        .first()
        .await
        .unwrap()
        .unwrap();
    app.get("/workspace/cairo")
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("panel.notifications.stream", Value::Null)
        .equals("panel.notifications.polling", 30);
    app.get("/workspace/cairo/notifications/stream")
        .acting_as(&karim)
        .await
        .assert_not_found();
    app.get("/workspace/cairo/notifications/unread")
        .acting_as(&karim)
        .header("Accept", "application/json")
        .await
        .assert_ok();

    // Guests have no stream.
    app.get("/admin/notifications/stream")
        .await
        .assert_redirect_to("/admin/login");
}
