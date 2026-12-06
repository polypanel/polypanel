//! A plugin with a star rating field, column, and entry, a store status switch in the top bar,
//! and an announcement above the dashboard. Its React half is `resources/js/plugins/store-tools.tsx`.
//!
//! It brings its own table (`database/plugins/store_tools`) and routes: anyone may ask whether the
//! store is open, at `/admin/store-tools/status`, and staff open and close it there.

use laravel::db::Values;
use laravel::prelude::*;
use polypanel::prelude::*;
use polypanel::record::Record;
use serde_json::{Value, json};

use crate::models::User;

laravel::db::migrations!(fn migrations = "database/plugins/store_tools");

/// What the panel takes: `Panel::make().plugin(StoreToolsPlugin::make().announcement(".."))`.
pub struct StoreToolsPlugin {
    announcement: Option<String>,
    publishing_goal: Option<u64>,
}

impl StoreToolsPlugin {
    pub fn make() -> Self {
        Self {
            announcement: None,
            publishing_goal: None,
        }
    }

    /// A dashboard widget with how many products are published, against this goal.
    #[must_use]
    pub fn publishing_goal(mut self, goal: u64) -> Self {
        self.publishing_goal = Some(goal);
        self
    }

    /// Show this message above the dashboard.
    #[must_use]
    pub fn announcement(mut self, message: impl Into<String>) -> Self {
        self.announcement = Some(message.into());
        self
    }
}

impl Plugin for StoreToolsPlugin {
    fn id(&self) -> &str {
        "store-tools"
    }

    fn migrations(&self) -> Option<laravel::db::Migrations> {
        Some(migrations())
    }

    fn register(&self, panel: PanelBuilder) -> PanelBuilder {
        let mut panel = panel
            .public_routes(|route| {
                route.get("/store-tools/status", status);
            })
            .routes(|route| {
                route.post("/store-tools/status", update_status);
            })
            .render_hook(RenderHook::TopbarEnd, "store-status")
            .translations(
                "ar",
                [
                    ("Store open", "المتجر مفتوح"),
                    ("Store closed", "المتجر مغلق"),
                    ("Open the store", "افتح المتجر"),
                    ("Close the store", "أغلق المتجر"),
                    ("Rating", "التقييم"),
                    (":count of :max stars", ":count من :max نجوم"),
                    ("Not rated", "بدون تقييم"),
                    ("Dismiss", "إخفاء"),
                    ("Publishing goal", "هدف النشر"),
                    (":count of :goal products published", "نُشر :count من :goal منتجات"),
                    ("Goal reached", "تحقّق الهدف"),
                ],
            );
        if let Some(goal) = self.publishing_goal {
            // A widget the plugin's React half draws, refreshed every 15 seconds.
            panel = panel.widget(
                CustomWidget::make("publishing-goal")
                    .heading("Publishing goal")
                    .prop("goal", goal)
                    .data(|_context| async move {
                        let published = laravel::db::table("products")
                            .filter(laravel::db::col("status").eq("published"))
                            .count()
                            .await?;
                        Ok(serde_json::Map::from_iter([("published".to_owned(), published.into())]))
                    })
                    .polling(15),
            );
        }
        if let Some(message) = &self.announcement {
            panel = panel.render_hook(
                RenderHook::ContentStart,
                HookComponent::make("announcement")
                    .prop("message", message.as_str())
                    .only_on(["dashboard"]),
            );
        }
        panel
    }
}

/// A 1-to-5 star rating, drawn by the plugin's `star-rating` components.
pub struct StarRating;

impl StarRating {
    pub fn make(name: impl Into<String>) -> Field {
        CustomField::make(name, "star-rating")
            .prop("max", 5)
            .min_value(1.0)
            .max_value(5.0)
    }

    pub fn column(name: impl Into<String>) -> Column {
        CustomColumn::make(name, "star-rating").prop("max", 5)
    }

    pub fn entry(name: impl Into<String>) -> Entry {
        CustomEntry::make(name, "star-rating").prop("max", 5)
    }
}

/// Whether the store is open: it is until staff close it.
async fn is_open() -> laravel::Result<bool> {
    let settings = laravel::db::table("store_settings").first::<Record>().await?;
    Ok(settings.is_none_or(|Record(row)| {
        row.get("is_open")
            .is_none_or(|open| open == &json!(true) || open == &json!(1))
    }))
}

/// `GET /{panel}/store-tools/status`, for anyone: `{ "open": true }`.
pub async fn status() -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "open": is_open().await? })))
}

/// `POST /{panel}/store-tools/status` with `{ "open": false }`: staff open or close the store.
pub async fn update_status(panel: CurrentPanel, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    let staff = viewer
        .user::<User>()
        .is_some_and(|user| user.email.ends_with("@example.com"));
    if !staff {
        return Err(laravel::abort(403));
    }
    let input: serde_json::Map<String, Value> = request.parse()?;
    let open = input.get("open").and_then(Value::as_bool).unwrap_or(true);
    let now = laravel::now();
    let table = laravel::db::table("store_settings");
    if table.clone().exists().await? {
        table
            .update(Values::new().set("is_open", open).set("updated_at", &now))
            .await?;
    } else {
        table
            .insert(
                Values::new()
                    .set("is_open", open)
                    .set("created_at", &now)
                    .set("updated_at", &now),
            )
            .await?;
    }
    Ok(Json(json!({ "open": open })))
}
