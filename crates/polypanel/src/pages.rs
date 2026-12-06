//! Custom pages and extra navigation items.

use std::future::Future;
use std::pin::Pin;

use serde_json::{Map, Value};

use crate::auth::Viewer;

/// A future returned by [`CustomPage::props`].
pub type PropsFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Map<String, Value>>> + Send + 'a>>;

/// A page of the panel that isn't a resource, such as reports or settings, served at
/// `/{panel}/{slug}` and listed in the navigation. Its React component (`component`) receives
/// the panel's `panel` prop, the page's `title`, and whatever `props` returns, and can wrap
/// itself in the panel's `Layout`:
///
/// ```ignore
/// struct Reports;
///
/// impl CustomPage for Reports {
///     fn slug(&self) -> &str { "reports" }
///     fn title(&self) -> String { "Reports".into() }
///     fn component(&self) -> &str { "Admin/Reports" }
///
///     fn props<'a>(&'a self, _viewer: &'a Viewer) -> PropsFuture<'a> {
///         Box::pin(async move {
///             let mut props = Map::new();
///             props.insert("orders".into(), json!(db::table("orders").count().await?));
///             Ok(props)
///         })
///     }
/// }
/// ```
pub trait CustomPage: Send + Sync + 'static {
    /// The URL segment, such as `reports`. Resources win when a slug is taken by both.
    fn slug(&self) -> &str;

    fn title(&self) -> String;

    /// The Inertia component that renders the page, such as `Admin/Reports`.
    fn component(&self) -> &str;

    /// A Heroicons outline name.
    fn navigation_icon(&self) -> &str {
        "document-text"
    }

    fn navigation_group(&self) -> Option<&str> {
        None
    }

    /// The [cluster](crate::Cluster) the page belongs to, by slug, as
    /// [`Resource::cluster`](crate::Resource::cluster).
    fn cluster(&self) -> Option<&str> {
        None
    }

    fn navigation_sort(&self) -> i32 {
        0
    }

    /// A short text next to the page in the navigation, as [`Resource::navigation_badge`](crate::Resource::navigation_badge).
    fn navigation_badge<'a>(&'a self, _viewer: &'a Viewer) -> crate::resource::BadgeFuture<'a> {
        crate::resource::no_badge()
    }

    /// The badge's color: `primary`, `gray`, `success`, `warning`, `danger`, or `info`.
    fn navigation_badge_color(&self) -> &str {
        "primary"
    }

    /// Whether the page is listed in the navigation (it's served either way).
    fn show_in_navigation(&self) -> bool {
        true
    }

    /// Whether `viewer` may open the page; others get a 403 and don't see it in the navigation.
    fn can_access(&self, _viewer: &Viewer) -> bool {
        true
    }

    /// The page's own props, next to `panel` and `title`.
    fn props<'a>(&'a self, _viewer: &'a Viewer) -> PropsFuture<'a> {
        Box::pin(async { Ok(Map::new()) })
    }
}

/// A link in the panel's navigation to any URL, such as the storefront or documentation.
#[derive(Clone, Debug)]
pub struct NavigationItem {
    pub(crate) label: String,
    pub(crate) url: String,
    pub(crate) icon: String,
    pub(crate) group: Option<String>,
    pub(crate) sort: i32,
    pub(crate) new_tab: bool,
}

impl NavigationItem {
    pub fn make(label: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            url: url.into(),
            icon: "link".into(),
            group: None,
            sort: 0,
            new_tab: false,
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = icon.into();
        self
    }

    #[must_use]
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    #[must_use]
    pub fn sort(mut self, sort: i32) -> Self {
        self.sort = sort;
        self
    }

    /// Open the link in a new browser tab.
    #[must_use]
    pub fn open_in_new_tab(mut self) -> Self {
        self.new_tab = true;
        self
    }
}

type VisibleFn = dyn Fn(&Viewer) -> bool + Send + Sync;

/// A link in the user menu, between the profile and signing out, such as the user's settings.
#[derive(Clone)]
pub struct UserMenuItem {
    pub(crate) label: String,
    pub(crate) url: String,
    pub(crate) icon: String,
    pub(crate) sort: i32,
    pub(crate) new_tab: bool,
    pub(crate) visible: Option<std::sync::Arc<VisibleFn>>,
}

impl UserMenuItem {
    /// A link to `url`: a full URL or a path such as `/docs`, or, without a leading `/`, a page
    /// of the panel, such as `reports`, which stays under the tenant in a tenant panel.
    pub fn make(label: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            url: url.into(),
            icon: "link".into(),
            sort: 0,
            new_tab: false,
            visible: None,
        }
    }

    /// A Heroicons outline name.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = icon.into();
        self
    }

    /// Items show in order of `sort`, then in the order they were added.
    #[must_use]
    pub fn sort(mut self, sort: i32) -> Self {
        self.sort = sort;
        self
    }

    /// Open the link in a new browser tab.
    #[must_use]
    pub fn open_in_new_tab(mut self) -> Self {
        self.new_tab = true;
        self
    }

    /// Show the item only to users for whom `visible` is true.
    #[must_use]
    pub fn visible(mut self, visible: impl Fn(&Viewer) -> bool + Send + Sync + 'static) -> Self {
        self.visible = Some(std::sync::Arc::new(visible));
        self
    }

    pub(crate) fn is_panel_page(&self) -> bool {
        !self.url.starts_with('/') && !self.url.contains("://")
    }
}
