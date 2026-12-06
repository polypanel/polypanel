//! Database notifications: messages saved for a user and shown under the bell in the panel's top
//! bar, with read state and actions.
//!
//! ```ignore
//! use polypanel::notifications::{Notification, NotificationAction};
//!
//! Notification::make()
//!     .title("Product published")
//!     .body("Mechanical Keyboard is in the storefront.")
//!     .success()
//!     .actions([NotificationAction::make("view").label("View").url("/admin/products/1").mark_as_read()])
//!     .send_to(user.id)
//!     .await?;
//! ```
//!
//! They're saved in the `notifications` table that Laravel uses, which `polypanel:notifications-table`
//! writes a migration for. A notification of your own can go there too, through the
//! [`Database`] channel.
//!
//! With [`PanelBuilder::broadcast_notifications`](crate::PanelBuilder::broadcast_notifications),
//! each signed-in page keeps a server-sent event stream open at `/{panel}/notifications/stream`,
//! and new notifications show as they are saved, without polling. The stream only reads the
//! signed-in user's notifications. A notification saved in the same process wakes it at once; one
//! saved by another process, such as a queue worker, within a couple of seconds.

use std::collections::HashSet;
use std::sync::LazyLock;
use std::time::Duration;

use laravel::db::{Value as DbValue, Values, col};
use laravel::http::sse::{Event, EventStream};
use laravel::notification;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::sync::broadcast;

use crate::handlers::deny;
use crate::panel::{CurrentPanel, Panel};
use crate::params::Params;
use crate::record::{self, Record};

/// The table notifications are saved in.
pub const TABLE: &str = "notifications";

/// What `type` holds for notifications PolyPanel saves.
const TYPE: &str = "polypanel";

/// How many notifications the bell loads at a time.
const PER_PAGE: u64 = 20;

/// How often an open stream checks the table, for notifications other processes saved.
const STREAM_CHECK: Duration = Duration::from_secs(2);
/// How long one stream stays open before the browser opens a new one.
const STREAM_MINUTES: i64 = 5;

/// Wakes the open streams of a user, by key, when a notification is saved for them here.
static SAVED: LazyLock<broadcast::Sender<String>> = LazyLock::new(|| broadcast::channel(256).0);

fn tag(user: &Value) -> String {
    match user {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// A notification for the panel's bell. Build it with [`make`](Self::make), then
/// [`send_to`](Self::send_to) a user.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    actions: Vec<NotificationAction>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    params: Map<String, Value>,
}

impl Notification {
    pub fn make() -> Self {
        Self::default()
    }

    /// The bold first line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Values for `:name` placeholders in the title and body, filled in after they're translated,
    /// as `.body(":count rows imported.").params([("count", 8)])`.
    #[must_use]
    pub fn params<K: Into<String>, V: Into<Value>>(mut self, params: impl IntoIterator<Item = (K, V)>) -> Self {
        self.params
            .extend(params.into_iter().map(|(name, value)| (name.into(), value.into())));
        self
    }

    /// The text under the title.
    #[must_use]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// A [heroicon](https://heroicons.com) name, such as `check-circle`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The icon's color: `primary`, `success`, `warning`, `danger`, `info`, or `gray`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// A green check.
    #[must_use]
    pub fn success(self) -> Self {
        self.icon("check-circle").color("success")
    }

    /// An amber warning sign.
    #[must_use]
    pub fn warning(self) -> Self {
        self.icon("exclamation-triangle").color("warning")
    }

    /// A red cross.
    #[must_use]
    pub fn danger(self) -> Self {
        self.icon("x-circle").color("danger")
    }

    /// A blue "i".
    #[must_use]
    pub fn info(self) -> Self {
        self.icon("information-circle").color("info")
    }

    /// Buttons and links under the body.
    #[must_use]
    pub fn actions(mut self, actions: impl IntoIterator<Item = NotificationAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// Save the notification for the user with this key, the `id` of the panel's user table.
    pub async fn send_to(&self, user: impl Into<Value>) -> laravel::Result<()> {
        self.send_to_many([user]).await
    }

    /// Save the notification for each of these users.
    pub async fn send_to_many<K: Into<Value>>(&self, users: impl IntoIterator<Item = K>) -> laravel::Result<()> {
        let data = serde_json::to_string(self).map_err(|error| laravel::Error::msg(error.to_string()))?;
        for user in users {
            let user = user.into();
            let Some(key) = record::key_value(&user) else {
                continue;
            };
            record::table(TABLE)
                .insert(
                    Values::new()
                        .set("id", laravel::str::uuid().to_string())
                        .set("type", TYPE)
                        .set("notifiable_type", "users")
                        .set("notifiable_id", key)
                        .set("data", data.clone())
                        .set("created_at", record::now())
                        .set("updated_at", record::now()),
                )
                .await?;
            // Nobody listening is fine.
            let _ = SAVED.send(tag(&user));
        }
        Ok(())
    }
}

/// A button or link in a [`Notification`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationAction {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    new_tab: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    button: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    mark_as_read: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    mark_as_unread: bool,
}

impl NotificationAction {
    /// An action named `name`; its label defaults to the name, as `view` → "View".
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Where the action goes.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Open the URL in a new tab.
    #[must_use]
    pub fn open_url_in_new_tab(mut self) -> Self {
        self.new_tab = true;
        self
    }

    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Show a button rather than a link.
    #[must_use]
    pub fn button(mut self) -> Self {
        self.button = true;
        self
    }

    /// Mark the notification as read when the action is clicked.
    #[must_use]
    pub fn mark_as_read(mut self) -> Self {
        self.mark_as_read = true;
        self
    }

    /// Mark the notification as unread when the action is clicked.
    #[must_use]
    pub fn mark_as_unread(mut self) -> Self {
        self.mark_as_unread = true;
        self
    }
}

/// The database notification channel, for notifications made with `#[notification]`:
///
/// ```ignore
/// use laravel::notification::{self, Receives};
/// use polypanel::notifications::{Database, Notification};
///
/// impl Receives<Database> for User {
///     fn route(&self) -> Option<serde_json::Value> {
///         Some(self.id.into())
///     }
/// }
///
/// #[notification]
/// impl OrderShipped {
///     #[via(Database)]
///     fn database(&self, _user: &User) -> laravel::Result<Notification> {
///         Ok(Notification::make().title("Order shipped").success())
///     }
/// }
/// ```
///
/// The route is the user's key. Queued sends work as for any channel.
#[derive(Debug, Clone, Copy)]
pub struct Database;

#[notification::channel(name = "polypanel.database")]
impl Database {
    async fn send(user: Value, message: Notification) -> laravel::Result<()> {
        message.send_to(user).await
    }
}

/// The signed-in user's key: a 404 when the panel has no notifications, a 403 for a guest.
fn owner(panel: &Panel, viewer: &crate::auth::Viewer) -> laravel::Result<DbValue<'static>> {
    if !panel.has_database_notifications() {
        return Err(laravel::abort(404));
    }
    deny(!viewer.is_guest())?;
    viewer
        .id
        .as_ref()
        .and_then(record::key_value)
        .ok_or_else(|| laravel::abort(403))
}

/// The user's notifications.
fn mine(owner: &DbValue<'static>) -> laravel::db::Builder {
    record::table(TABLE)
        .filter(col("notifiable_type").eq("users"))
        .filter(col("notifiable_id").eq(owner.clone()))
}

/// How many notifications `viewer` hasn't read, for the bell's badge.
pub(crate) async fn unread_count(viewer: &crate::auth::Viewer) -> laravel::Result<u64> {
    let Some(owner) = viewer.id.as_ref().and_then(record::key_value) else {
        return Ok(0);
    };
    mine(&owner).filter(col("read_at").is_null()).count().await
}

/// One saved notification as the bell shows it.
fn present(row: Record) -> Value {
    let row = row.0;
    let data = match row.get("data") {
        Some(Value::String(text)) => serde_json::from_str::<Map<String, Value>>(text).unwrap_or_default(),
        Some(Value::Object(data)) => data.clone(),
        _ => Map::new(),
    };
    json!({
        "id": row.get("id"),
        "title": data.get("title").cloned().unwrap_or(Value::Null),
        "body": data.get("body").cloned().unwrap_or(Value::Null),
        "icon": data.get("icon").cloned().unwrap_or(Value::Null),
        "color": data.get("color").cloned().unwrap_or(Value::Null),
        "actions": data.get("actions").cloned().unwrap_or_else(|| json!([])),
        "params": data.get("params").cloned().unwrap_or_else(|| json!({})),
        "read": row.get("read_at").is_some_and(|value| !value.is_null()),
        "createdAt": row.get("created_at"),
    })
}

#[laravel::query]
struct PageQuery {
    page: Option<u64>,
}

/// `GET /{panel}/notifications?page=`: the signed-in user's notifications, newest first.
pub async fn index(panel: CurrentPanel, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let owner = owner(&panel, &viewer)?;
    let query: PageQuery = request.query().await?;
    let page = query.page.unwrap_or(1).max(1);
    // One more than a page, to know whether there's another.
    let rows = mine(&owner)
        .order_by(col("created_at").desc())
        .order_by(col("id").desc())
        .offset((page - 1) * PER_PAGE)
        .limit(PER_PAGE + 1)
        .get::<Record>()
        .await?;
    let more = rows.len() as u64 > PER_PAGE;
    let notifications: Vec<Value> = rows.into_iter().take(PER_PAGE as usize).map(present).collect();
    Ok(Json(json!({
        "notifications": notifications,
        "unread": unread_count(&viewer).await?,
        "hasMore": more,
        "page": page,
        // An absolute time, compared with `createdAt` in the browser.
        "now": laravel::now().timestamp().to_string(),
    })))
}

/// `GET /{panel}/notifications/unread`: the badge's count, for polling.
pub async fn unread(panel: CurrentPanel, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    owner(&panel, &viewer)?;
    Ok(Json(json!({ "unread": unread_count(&viewer).await? })))
}

/// Waits until a notification is saved here for the user `tag`.
async fn saved_for(receiver: &mut broadcast::Receiver<String>, tag: &str) {
    loop {
        match receiver.recv().await {
            Ok(saved) if saved == tag => return,
            Ok(_) => {}
            // Some were missed: one of them may have been the user's.
            Err(broadcast::error::RecvError::Lagged(_)) => return,
            Err(broadcast::error::RecvError::Closed) => std::future::pending().await,
        }
    }
}

fn unread_event(count: u64) -> Event {
    Event::new("unread", json!({ "unread": count }).to_string())
}

/// `GET /{panel}/notifications/stream`: the signed-in user's new notifications, as server-sent
/// events. `unread` events carry the badge's count, sent first and whenever it changes;
/// `notification` events a new notification, as the bell shows it, with the count. The stream
/// ends after a few minutes, and the browser opens a new one.
pub async fn stream(panel: CurrentPanel, request: Request) -> laravel::Result<EventStream> {
    if !panel.has_broadcast_notifications() {
        return Err(laravel::abort(404));
    }
    let viewer = panel.viewer(&request).await?;
    let owner = owner(&panel, &viewer)?;
    let user = tag(viewer.id.as_ref().unwrap_or(&Value::Null));
    let ends = laravel::now().checked_add(STREAM_MINUTES.minutes())?;
    // Notifications saved from now on, at the timestamps' precision: those already there in this
    // second are left out by their key.
    let since = record::now();
    Ok(EventStream::channel(async move |events| {
        let mut wake = SAVED.subscribe();
        let new = || {
            mine(&owner)
                .filter(col("created_at").ge(since.clone()))
                .order_by(col("created_at"))
                .order_by(col("id"))
        };
        let key = |row: &Record| row.0.get("id").map(tag).unwrap_or_default();
        let mut seen: HashSet<String> = new().get::<Record>().await?.iter().map(key).collect();
        let unread = || mine(&owner).filter(col("read_at").is_null()).count();
        let mut count = unread().await?;
        events.send(unread_event(count)).await?;
        loop {
            tokio::select! {
                () = saved_for(&mut wake, &user) => {}
                () = tokio::time::sleep(STREAM_CHECK) => {}
            }
            let rows: Vec<Record> = new()
                .get::<Record>()
                .await?
                .into_iter()
                .filter(|row| seen.insert(key(row)))
                .collect();
            let now = unread().await?;
            for row in rows {
                events
                    .send(Event::new(
                        "notification",
                        json!({ "notification": present(row), "unread": now }).to_string(),
                    ))
                    .await?;
            }
            if now != count {
                count = now;
                events.send(unread_event(count)).await?;
            }
            if laravel::now() >= ends {
                return Ok(());
            }
        }
    })
    .without_end_event())
}

/// Run `change` on one of the user's notifications, or 404, then answer with the badge's count.
async fn with_one(
    panel: &Panel,
    request: &Request,
    id: &str,
    change: impl AsyncFnOnce(laravel::db::Builder) -> laravel::Result<u64>,
) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(request).await?;
    let owner = owner(panel, &viewer)?;
    let found = mine(&owner).filter(col("id").eq(id.to_owned()));
    if !found.exists().await? {
        return Err(laravel::abort(404));
    }
    change(found).await?;
    Ok(Json(json!({ "unread": unread_count(&viewer).await? })))
}

/// `POST /{panel}/notifications/{id}/read`.
pub async fn mark_read(
    panel: CurrentPanel,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    with_one(&panel, &request, &id, async |found| {
        found
            .update(
                Values::new()
                    .set("read_at", record::now())
                    .set("updated_at", record::now()),
            )
            .await
    })
    .await
}

/// `POST /{panel}/notifications/{id}/unread`.
pub async fn mark_unread(
    panel: CurrentPanel,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    with_one(&panel, &request, &id, async |found| {
        found
            .update(
                Values::new()
                    .set("read_at", DbValue::Timestamp(None))
                    .set("updated_at", record::now()),
            )
            .await
    })
    .await
}

/// `DELETE /{panel}/notifications/{id}`.
pub async fn destroy(
    panel: CurrentPanel,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    with_one(&panel, &request, &id, async |found| found.delete().await).await
}

/// `POST /{panel}/notifications/read-all`.
pub async fn mark_all_read(panel: CurrentPanel, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let owner = owner(&panel, &viewer)?;
    mine(&owner)
        .filter(col("read_at").is_null())
        .update(
            Values::new()
                .set("read_at", record::now())
                .set("updated_at", record::now()),
        )
        .await?;
    Ok(Json(json!({ "unread": 0 })))
}

/// `DELETE /{panel}/notifications`: delete all of the user's notifications.
pub async fn clear(panel: CurrentPanel, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let owner = owner(&panel, &viewer)?;
    mine(&owner).delete().await?;
    Ok(Json(json!({ "unread": 0 })))
}

/// The migration `polypanel:notifications-table` writes: Laravel's `notifications` table.
pub(crate) const MIGRATION: &str = r#"use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notifications", |table| {
            table.uuid("id").primary();
            table.string("type");
            table.morphs("notifiable");
            table.text("data");
            table.timestamp("read_at").nullable();
            table.timestamps();
        })
        .await
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifications_serialize_what_they_set() {
        let notification = Notification::make()
            .title("Saved")
            .success()
            .actions([NotificationAction::make("view").url("/admin/products/1").mark_as_read()]);
        assert_eq!(
            serde_json::to_value(&notification).unwrap(),
            json!({
                "title": "Saved",
                "icon": "check-circle",
                "color": "success",
                "actions": [{ "name": "view", "url": "/admin/products/1", "markAsRead": true }],
            })
        );
        let back: Notification = serde_json::from_value(serde_json::to_value(&notification).unwrap()).unwrap();
        assert_eq!(back, notification);
    }
}
