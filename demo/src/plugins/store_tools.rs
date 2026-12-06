//! A plugin with a star rating field, column, and entry, a store status badge in the top bar,
//! and an announcement above the dashboard. Its React half is `resources/js/plugins/store-tools.tsx`.

use tram::prelude::*;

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

    fn register(&self, panel: PanelBuilder) -> PanelBuilder {
        let mut panel = panel.render_hook(RenderHook::TopbarEnd, "store-status").translations(
            "ar",
            [
                ("Store open", "المتجر مفتوح"),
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
