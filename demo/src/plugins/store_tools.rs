//! A plugin with a star rating field, column, and entry, a store status badge in the top bar,
//! and an announcement above the dashboard. Its React half is `resources/js/plugins/store-tools.tsx`.

use tram::prelude::*;

/// What the panel takes: `Panel::make().plugin(StoreToolsPlugin::make().announcement(".."))`.
pub struct StoreToolsPlugin {
    announcement: Option<String>,
}

impl StoreToolsPlugin {
    pub fn make() -> Self {
        Self { announcement: None }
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
            ],
        );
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
