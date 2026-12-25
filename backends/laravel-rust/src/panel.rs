//! A panel: a set of resources and widgets served under one path, such as `/admin`.

use std::sync::Arc;

use serde_json::{Value, json};

use laravel::auth::Authenticatable;
use laravel::prelude::Request;

use crate::auth::{UserLoader, Viewer};
use crate::i18n::{self, Translations};
use crate::login::{self, Routes};
use crate::pages::{CustomPage, NavigationItem, UserMenuItem};
use crate::plugins::Plugin;
use crate::render_hooks::{HookComponent, RenderHook, RenderHooks};
use crate::resource::Resource;
use crate::structure::Cluster;
use crate::widgets::Widget;

/// The first segments of a tenant panel's URLs that aren't under a tenant: the user's own pages.
const UNSCOPED: &[&str] = &[
    "login",
    "logout",
    "profile",
    "register",
    "forgot-password",
    "reset-password",
    "email-verification",
    "locale",
    crate::tenancy::REGISTER,
];

/// Whether `segment`, first in a tenant panel's URL, is one of the user's own pages rather than
/// a tenant.
pub(crate) fn is_unscoped(segment: &str) -> bool {
    UNSCOPED.contains(&segment)
}

/// The session key holding the language chosen in the language menu.
pub(crate) const LOCALE: &str = "polypanel.locale";

/// Every panel the application serves, for finding the one a request or a job is for.
#[derive(Clone, Default)]
pub struct Panels {
    /// Longest path first, so `/admin/shop` wins over `/admin`.
    panels: Vec<Panel>,
}

impl Panels {
    pub(crate) fn new(mut panels: Vec<Panel>) -> Self {
        panels.sort_by_key(|panel| std::cmp::Reverse(panel.path().len()));
        Self { panels }
    }

    /// The panel serving the URL path `path`.
    pub fn for_path(&self, path: &str) -> Option<&Panel> {
        self.panels.iter().find(|panel| {
            let prefix = panel.path().trim_end_matches('/');
            prefix.is_empty() || path == prefix || path.starts_with(&format!("{prefix}/"))
        })
    }

    /// The panel with the id `id`.
    pub fn get(&self, id: &str) -> Option<&Panel> {
        self.panels.iter().find(|panel| panel.id() == id)
    }

    /// Every panel, longest path first.
    pub fn all(&self) -> &[Panel] {
        &self.panels
    }
}

/// A handler argument: the panel the request's URL is under.
///
/// ```ignore
/// pub async fn report(panel: CurrentPanel, request: Request) -> laravel::Result<Response> {
///     let viewer = panel.viewer(&request).await?;
///     // ...
/// }
/// ```
pub struct CurrentPanel(pub Panel);

impl std::ops::Deref for CurrentPanel {
    type Target = Panel;

    fn deref(&self) -> &Panel {
        &self.0
    }
}

impl<S: Send + Sync> laravel::axum::extract::FromRequestParts<S> for CurrentPanel {
    type Rejection = laravel::Error;

    async fn from_request_parts(
        parts: &mut laravel::axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let panels = laravel::resolve::<Panels>().await?;
        panels
            .for_path(parts.uri.path())
            .cloned()
            .map(CurrentPanel)
            .ok_or_else(|| laravel::abort(404))
    }
}

/// The panel's configuration, shared by every request through [`CurrentPanel`].
#[derive(Clone)]
pub struct Panel {
    inner: Arc<PanelInner>,
}

struct PanelInner {
    id: String,
    path: String,
    brand_name: String,
    primary_color: String,
    authenticated: bool,
    user: Option<UserLoader>,
    login: Option<Routes>,
    registration: bool,
    /// Database notifications under a bell, and how often (in seconds) the bell checks for new ones.
    notifications: Option<Option<u64>>,
    broadcast_notifications: bool,
    password_reset: bool,
    email_verification: bool,
    /// Multi-factor authentication: `Some(required)`.
    mfa: Option<bool>,
    email_mfa: bool,
    user_table: String,
    user_key: String,
    resources: Vec<Arc<dyn Resource>>,
    pages: Vec<Arc<dyn CustomPage>>,
    clusters: Vec<Cluster>,
    navigation_items: Vec<NavigationItem>,
    navigation_groups: Vec<String>,
    widgets: Vec<Widget>,
    dashboard_filters: Vec<crate::forms::Field>,
    locale: String,
    locales: Vec<String>,
    translations: Translations,
    plugins: Vec<Arc<dyn Plugin>>,
    render_hooks: RenderHooks,
    /// Which logged-in users may use the panel.
    access: Option<Arc<AccessFn>>,
    /// Optional callback resolving RBAC roles for a logged-in `Viewer`.
    roles_resolver: Option<Arc<RolesFn>>,
    tenancy: Option<crate::tenancy::Tenancy>,
    /// Routes of the application's or plugins' own, behind the panel's login.
    routes: Vec<Arc<RoutesFn>>,
    /// Routes anyone reaches.
    public_routes: Vec<Arc<RoutesFn>>,
    theme: Theme,
    brand: Brand,
    /// Whether the sidebar folds down to icons on wide screens.
    sidebar_collapsible: bool,
    /// Whether the navigation sits in the top bar instead of a sidebar.
    top_navigation: bool,
    user_menu_items: Vec<UserMenuItem>,
    /// Whether saving, deleting, and actions run in a database transaction.
    database_transactions: bool,
    /// Whether forms warn before the user leaves them with unsaved changes.
    unsaved_changes_alerts: bool,
    /// Whether a new email address on the profile waits for a link sent to it.
    email_change_verification: bool,
    /// Whether published dynamic schemas in `SchemaEngine` are served alongside traditional resources.
    dynamic_modules: bool,
    /// Whether the Visual Module Builder Studio UI and API (`/builder`) are enabled.
    builder: bool,
    /// Optional custom `SchemaEngine` backing dynamic modules (defaults to `DatabaseDriver` + `SchemaLinter`).
    schema_engine: Option<Arc<crate::engine::SchemaEngine>>,
}

/// The panel's logo and favicon.
#[derive(Clone, Default)]
struct Brand {
    logo: Option<String>,
    dark_logo: Option<String>,
    logo_height: Option<String>,
    favicon: Option<String>,
}

impl Brand {
    fn props(&self) -> Value {
        json!({
            "logo": self.logo,
            "darkLogo": self.dark_logo.as_ref().or(self.logo.as_ref()),
            "logoHeight": self.logo_height.as_deref().unwrap_or("2rem"),
            "favicon": self.favicon,
        })
    }
}

type AccessFn = dyn Fn(&Viewer) -> bool + Send + Sync;
type RolesFn = dyn Fn(&Viewer) -> Vec<String> + Send + Sync;
type RoutesFn = dyn Fn(&mut laravel::routing::Router) + Send + Sync;

/// The panel's font, stylesheets, and CSS variables, beyond its primary color.
#[derive(Clone, Default)]
struct Theme {
    /// The font family, and the stylesheet that loads it.
    font: Option<(String, String)>,
    stylesheets: Vec<String>,
    variables: Vec<(String, String)>,
}

impl Theme {
    fn props(&self) -> Value {
        json!({
            "font": self.font.as_ref().map(|(family, url)| json!({ "family": family, "url": url })),
            "stylesheets": self.stylesheets,
            "variables": self
                .variables
                .iter()
                .map(|(name, value)| (name.clone(), Value::from(value.as_str())))
                .collect::<serde_json::Map<String, Value>>(),
        })
    }
}

/// Builds a [`Panel`]. Start with [`Panel::make`].
pub struct PanelBuilder {
    inner: PanelInner,
}

impl Panel {
    /// Start a panel with the id `admin`, served at `/admin`.
    pub fn make() -> PanelBuilder {
        PanelBuilder {
            inner: PanelInner {
                id: "admin".into(),
                path: "/admin".into(),
                brand_name: "Admin".into(),
                primary_color: "amber".into(),
                authenticated: false,
                user: None,
                login: None,
                registration: false,
                notifications: None,
                broadcast_notifications: false,
                password_reset: false,
                mfa: None,
                email_mfa: false,
                email_verification: false,
                user_table: "users".into(),
                user_key: "id".into(),
                resources: Vec::new(),
                pages: Vec::new(),
                clusters: Vec::new(),
                navigation_items: Vec::new(),
                navigation_groups: Vec::new(),
                widgets: Vec::new(),
                dashboard_filters: Vec::new(),
                locale: "en".into(),
                locales: Vec::new(),
                translations: Translations::default(),
                plugins: Vec::new(),
                render_hooks: RenderHooks::default(),
                access: None,
                roles_resolver: None,
                tenancy: None,
                routes: Vec::new(),
                public_routes: Vec::new(),
                theme: Theme::default(),
                brand: Brand::default(),
                sidebar_collapsible: false,
                top_navigation: false,
                user_menu_items: Vec::new(),
                database_transactions: false,
                unsaved_changes_alerts: false,
                email_change_verification: false,
                dynamic_modules: false,
                builder: false,
                schema_engine: None,
            },
        }
    }

    pub fn id(&self) -> &str {
        &self.inner.id
    }

    /// The URL path the panel is served at, such as `/admin`.
    pub fn path(&self) -> &str {
        &self.inner.path
    }

    /// How the panel's records belong to tenants, if they do.
    pub fn tenancy(&self) -> Option<&crate::tenancy::Tenancy> {
        self.inner.tenancy.as_ref()
    }

    /// Whether `viewer` may use the panel. Guests are let through here; the login decides about
    /// them.
    pub fn can_access(&self, viewer: &Viewer) -> bool {
        viewer.is_guest() || self.inner.access.as_ref().is_none_or(|access| access(viewer))
    }

    pub fn requires_authentication(&self) -> bool {
        self.inner.authenticated
    }

    pub fn brand_name(&self) -> &str {
        &self.inner.brand_name
    }

    pub fn primary_color(&self) -> &str {
        &self.inner.primary_color
    }

    /// The `theme` prop of every page: the font, stylesheets, and CSS variables.
    pub(crate) fn theme(&self) -> Value {
        self.inner.theme.props()
    }

    /// The `brand` prop of every page: the logo, its dark mode version, its height, and the
    /// favicon.
    pub(crate) fn brand(&self) -> Value {
        self.inner.brand.props()
    }

    /// The user menu's own items `viewer` may see, in order.
    fn user_menu_items(&self, viewer: &Viewer) -> Vec<Value> {
        let mut items: Vec<&UserMenuItem> = self
            .inner
            .user_menu_items
            .iter()
            .filter(|item| item.visible.as_ref().is_none_or(|visible| visible(viewer)))
            .collect();
        items.sort_by_key(|item| item.sort);
        items
            .into_iter()
            .map(|item| {
                let page = item.is_panel_page();
                json!({
                    "label": item.label,
                    "icon": item.icon,
                    "url": if page { self.url(&[item.url.as_str()]) } else { item.url.clone() },
                    "external": !page,
                    "newTab": item.new_tab,
                })
            })
            .collect()
    }

    /// The routes the panel's members reach, from [`PanelBuilder::routes`].
    pub(crate) fn extra_routes(&self) -> &[Arc<RoutesFn>] {
        &self.inner.routes
    }

    /// The routes anyone reaches, from [`PanelBuilder::public_routes`].
    pub(crate) fn public_routes(&self) -> &[Arc<RoutesFn>] {
        &self.inner.public_routes
    }

    /// Whether the panel serves its own login, logout, and profile pages.
    pub fn has_login(&self) -> bool {
        self.inner.login.is_some()
    }

    /// Whether guests can create an account at `{path}/register`.
    /// Whether new notifications reach open pages as they are saved, over a server-sent event
    /// stream.
    pub fn has_broadcast_notifications(&self) -> bool {
        self.inner.notifications.is_some() && self.inner.broadcast_notifications
    }

    /// Whether the top bar has the bell of [database notifications](crate::notifications).
    pub fn has_database_notifications(&self) -> bool {
        self.inner.notifications.is_some()
    }

    pub fn has_registration(&self) -> bool {
        self.inner.registration
    }

    /// Whether guests can reset a forgotten password by email.
    pub fn has_password_reset(&self) -> bool {
        self.inner.password_reset
    }

    /// Whether users can protect their account with an authenticator app.
    pub fn has_multi_factor_authentication(&self) -> bool {
        self.inner.mfa.is_some()
    }

    /// Whether users can get a code by email after their password when they log in.
    pub fn has_email_authentication(&self) -> bool {
        self.inner.email_mfa
    }

    /// Whether users must set up an authenticator app before they use the panel.
    pub fn requires_multi_factor_authentication(&self) -> bool {
        self.inner.mfa == Some(true)
    }

    /// Whether saving, deleting, and actions run in a database transaction, unless a resource
    /// says otherwise with [`Resource::database_transactions`].
    pub fn has_database_transactions(&self) -> bool {
        self.inner.database_transactions
    }

    /// Whether published dynamic schemas in [`SchemaEngine`](crate::engine::SchemaEngine) are
    /// served alongside traditional [`Resource`]s.
    pub fn has_dynamic_modules(&self) -> bool {
        self.inner.dynamic_modules
    }

    /// Whether the Visual Module Builder Studio and API (`/builder`) are enabled.
    pub fn has_builder(&self) -> bool {
        self.inner.builder
    }

    /// The [`SchemaEngine`](crate::engine::SchemaEngine) backing this panel's dynamic modules.
    ///
    /// Returns the custom engine passed to [`PanelBuilder::schema_engine`] if set, otherwise a
    /// default engine backed by [`DatabaseDriver`](crate::engine::DatabaseDriver) with
    /// [`SchemaLinter`](crate::engine::SchemaLinter) attached.
    pub fn schema_engine(&self) -> Arc<crate::engine::SchemaEngine> {
        if let Some(engine) = &self.inner.schema_engine {
            return Arc::clone(engine);
        }
        Arc::new(crate::engine::SchemaEngine::new(Arc::new(
            crate::engine::DatabaseDriver::new(crate::engine::TABLE),
        )))
    }

    /// Whether a new email address on the profile page waits for a link sent to it.
    pub fn has_email_change_verification(&self) -> bool {
        self.inner.email_change_verification
    }

    /// Whether users must verify their email address before they use the panel.
    pub fn has_email_verification(&self) -> bool {
        self.inner.email_verification
    }

    pub(crate) fn login_routes(&self) -> Option<&Routes> {
        self.inner.login.as_ref()
    }

    /// The table the profile page updates.
    pub fn user_table(&self) -> &str {
        &self.inner.user_table
    }

    pub(crate) fn user_key(&self) -> &str {
        &self.inner.user_key
    }

    pub fn resources(&self) -> &[Arc<dyn Resource>] {
        &self.inner.resources
    }

    pub fn widgets(&self) -> &[Widget] {
        &self.inner.widgets
    }

    /// The form above the dashboard's widgets, if it has filters.
    pub(crate) fn dashboard_filter_form(&self) -> Option<crate::forms::Form> {
        (!self.inner.dashboard_filters.is_empty()).then(|| {
            crate::forms::Form::make()
                .columns(4)
                .schema(self.inner.dashboard_filters.clone())
        })
    }

    /// The dashboard filters' values in a request's `filters`, by field name: a value for each
    /// field, `null` when it's empty.
    pub(crate) fn dashboard_filter_values(
        &self,
        given: &std::collections::HashMap<String, String>,
    ) -> serde_json::Map<String, Value> {
        let mut values = serde_json::Map::new();
        if let Some(form) = self.dashboard_filter_form() {
            for field in form.visible(false) {
                let value = given
                    .get(field.name())
                    .filter(|value| !value.is_empty())
                    .map_or(Value::Null, |value| Value::String(value.clone()));
                values.insert(field.name().to_owned(), value);
            }
        }
        values
    }

    pub fn page(&self, slug: &str) -> Option<&Arc<dyn CustomPage>> {
        self.inner.pages.iter().find(|page| page.slug() == slug)
    }

    pub fn pages(&self) -> &[Arc<dyn CustomPage>] {
        &self.inner.pages
    }

    pub fn clusters(&self) -> &[Cluster] {
        &self.inner.clusters
    }

    pub fn cluster(&self, slug: &str) -> Option<&Cluster> {
        self.inner.clusters.iter().find(|cluster| cluster.slug == slug)
    }

    /// The plugin of type `P` the panel took, to read its options:
    /// `panel.plugin::<BlogPlugin>()`.
    pub fn plugin<P: Plugin>(&self) -> Option<&P> {
        self.inner
            .plugins
            .iter()
            .find_map(|plugin| (plugin.as_ref() as &dyn std::any::Any).downcast_ref::<P>())
    }

    /// The render hooks' components for the page `scope`: a resource or page slug, `dashboard`,
    /// or `login`.
    pub(crate) fn render_hooks(&self, scope: &str) -> Value {
        self.inner.render_hooks.to_json(scope)
    }

    /// Every plugin the panel took.
    pub(crate) fn plugins(&self) -> &[Arc<dyn Plugin>] {
        &self.inner.plugins
    }

    /// Whether the panel took a plugin with this [`id`](Plugin::id).
    pub fn has_plugin(&self, id: &str) -> bool {
        self.inner.plugins.iter().any(|plugin| plugin.id() == id)
    }

    pub fn resource(&self, slug: &str) -> Option<&Arc<dyn Resource>> {
        self.inner.resources.iter().find(|resource| resource.slug() == slug)
    }

    pub(crate) fn url(&self, segments: &[&str]) -> String {
        let mut url = self.inner.path.clone();
        // In a tenant panel, everything but the user's own pages is under the tenant.
        if self.inner.tenancy.is_some()
            && !segments.first().is_some_and(|first| UNSCOPED.contains(first))
            && let Some(tenant) = crate::tenancy::current()
        {
            url.push('/');
            url.push_str(&tenant.slug);
        }
        // A clustered resource or page is under its cluster, a nested resource under its parent
        // record.
        let before = segments
            .first()
            .map(|first| crate::structure::segments_before(self, first))
            .unwrap_or_default();
        for segment in before.iter().map(String::as_str).chain(segments.iter().copied()) {
            url.push('/');
            url.push_str(segment);
        }
        url
    }

    /// The user viewing the panel, read with the type given to [`PanelBuilder::user`].
    pub async fn viewer(&self, request: &Request) -> laravel::Result<Viewer> {
        let mut viewer = match &self.inner.user {
            Some(loader) => {
                if let Some(tenant) = crate::tenancy::current()
                    && tenant.is_multi_database()
                    && !tenant.landlord_connection.is_empty()
                {
                    laravel::db::using_connection(tenant.landlord_connection.clone(), loader.load(request)).await?
                } else {
                    loader.load(request).await?
                }
            }
            None => Viewer::default(),
        };
        if !viewer.is_guest()
            && let Some(resolver) = &self.inner.roles_resolver
        {
            viewer.roles = resolver(&viewer);
        }
        viewer.locale = self.locale_for(request);
        Ok(viewer)
    }

    /// The language chosen in the language menu, else the panel's default.
    pub(crate) fn locale_for(&self, request: &Request) -> String {
        request
            .session()
            .ok()
            .and_then(|session| session.get::<String>(LOCALE))
            .filter(|locale| self.supports(locale))
            .unwrap_or_else(|| self.inner.locale.clone())
    }

    pub(crate) fn supports(&self, locale: &str) -> bool {
        locale == self.inner.locale || self.inner.locales.iter().any(|known| known == locale)
    }

    /// `text` in `locale`, from PolyPanel's translations and the app's, with `:name` placeholders
    /// filled from `params`.
    pub fn translate(&self, locale: &str, text: &str, params: &[(&str, &str)]) -> String {
        self.inner.translations.get(locale, text, params)
    }

    /// The `locale`, `direction`, language menu, and translations every page receives.
    pub(crate) fn language(&self, locale: &str) -> Value {
        let mut locales: Vec<&String> = std::iter::once(&self.inner.locale)
            .chain(self.inner.locales.iter())
            .collect();
        locales.dedup();
        json!({
            "locale": locale,
            "direction": if i18n::is_rtl(locale) { "rtl" } else { "ltr" },
            "locales": if locales.len() > 1 {
                locales.iter().map(|code| json!({ "code": code, "label": i18n::native_name(code) })).collect::<Vec<_>>()
            } else {
                Vec::new()
            },
            "localeUrl": self.url(&["locale"]),
            "translations": self.inner.translations.all(locale),
        })
    }

    /// The props every panel page receives: branding, and navigation to the resources `viewer`
    /// may list.
    pub(crate) async fn shell(&self, active: Option<&str>, viewer: &Viewer) -> laravel::Result<Value> {
        // Nested resources are reached from their parent's records.
        let resources: Vec<&Arc<dyn Resource>> = self
            .inner
            .resources
            .iter()
            .filter(|resource| resource.parent().is_none() && resource.can_view_any(viewer))
            .collect();
        let hooks = self.render_hooks(active.unwrap_or("dashboard"));
        // A nested resource's pages are its parent's, in the navigation.
        let active: Option<String> = active.map(|slug| {
            self.resource(slug)
                .and_then(|resource| resource.parent())
                .map_or_else(|| slug.to_owned(), |parent| parent.resource().to_owned())
        });
        let active = active.as_deref();
        let active_cluster = active.and_then(|slug| match self.resource(slug) {
            Some(resource) => resource.cluster(),
            None => self.page(slug).and_then(|page| page.cluster()),
        });

        // (group, sort, item) for resources, custom pages, clusters, and links alike.
        let mut entries: Vec<(Option<String>, i32, Value)> = Vec::new();
        for resource in resources.iter().filter(|resource| resource.cluster().is_none()) {
            let slug = resource.slug();
            let badge = resource.navigation_badge(viewer).await?;
            entries.push((
                resource.navigation_group().map(str::to_owned),
                resource.navigation_sort(),
                json!({
                    "label": resource.plural_model_label(),
                    "icon": resource.navigation_icon(),
                    "url": self.url(&[&slug]),
                    "active": active == Some(slug.as_str()),
                    "external": false,
                    "badge": badge.map(|text| json!({
                        "text": text,
                        "color": resource.navigation_badge_color(),
                        "tooltip": resource.navigation_badge_tooltip(),
                    })),
                }),
            ));
        }
        if self.has_dynamic_modules() {
            for module in crate::dynamic::DynamicModuleResolver::for_panel(&self.schema_engine(), self).await? {
                let slug = crate::dynamic::DynamicModuleResolver::slug_for(&module);
                entries.push((
                    crate::dynamic::schema_navigation_group(&module),
                    crate::dynamic::schema_navigation_sort(&module),
                    json!({
                        "label": crate::dynamic::schema_plural_label(&module),
                        "icon": crate::dynamic::schema_navigation_icon(&module),
                        "url": self.url(&[&slug]),
                        "active": active == Some(slug.as_str()),
                        "external": false,
                        "badge": Value::Null,
                    }),
                ));
            }
        }
        if self.has_builder() {
            let is_ar = viewer.locale() == "ar";
            entries.push((
                Some(if is_ar { "الاستوديو" } else { "Studio" }.to_owned()),
                999,
                json!({
                    "label": if is_ar { "منشئ الوحدات" } else { "Module Builder" },
                    "icon": "wrench-screwdriver",
                    "url": self.url(&["builder"]),
                    "active": active == Some("__builder"),
                    "external": false,
                    "badge": Value::Null,
                }),
            ));
        }
        for page in &self.inner.pages {
            if !page.show_in_navigation() || page.cluster().is_some() || !page.can_access(viewer) {
                continue;
            }
            let badge = page.navigation_badge(viewer).await?;
            entries.push((
                page.navigation_group().map(str::to_owned),
                page.navigation_sort(),
                json!({
                    "label": page.title(),
                    "icon": page.navigation_icon(),
                    "url": self.url(&[page.slug()]),
                    "active": active == Some(page.slug()),
                    "external": false,
                    "badge": badge.map(|text| json!({ "text": text, "color": page.navigation_badge_color() })),
                }),
            ));
        }
        let mut sub_navigation = Value::Null;
        for cluster in &self.inner.clusters {
            let members = crate::structure::members(self, &cluster.slug, viewer);
            if members.is_empty() {
                continue;
            }
            let current = active_cluster == Some(cluster.slug.as_str());
            if current {
                let items: Vec<Value> = members
                    .into_iter()
                    .map(|mut item| {
                        item["active"] = json!(active == item["slug"].as_str());
                        item
                    })
                    .collect();
                sub_navigation = json!({ "label": cluster.label, "items": items });
            }
            entries.push((
                cluster.group.clone(),
                cluster.sort,
                json!({
                    "label": cluster.label,
                    "icon": cluster.icon,
                    "url": self.url(&[&cluster.slug]),
                    "active": current,
                    "external": false,
                    "badge": null,
                }),
            ));
        }
        for item in &self.inner.navigation_items {
            entries.push((
                item.group.clone(),
                item.sort,
                json!({
                    "label": item.label,
                    "icon": item.icon,
                    "url": item.url,
                    "active": false,
                    "external": true,
                    "newTab": item.new_tab,
                }),
            ));
        }

        // Ungrouped items first, then groups in the order given to `navigation_groups`, then the
        // rest by name; within a group, by sort.
        let rank = |group: &Option<String>| match group {
            None => (0, 0, String::new()),
            Some(name) => match self.inner.navigation_groups.iter().position(|known| known == name) {
                Some(position) => (1, position, String::new()),
                None => (2, 0, name.clone()),
            },
        };
        entries.sort_by(|left, right| rank(&left.0).cmp(&rank(&right.0)).then(left.1.cmp(&right.1)));
        let navigation: Vec<Value> = entries
            .into_iter()
            .map(|(group, _, mut item)| {
                item["group"] = json!(group);
                item
            })
            .collect();

        let language = self.language(viewer.locale());
        let notifications = match self.inner.notifications {
            Some(polling) if !viewer.is_guest() => json!({
                "url": self.url(&["notifications"]),
                "unread": crate::notifications::unread_count(viewer).await?,
                "polling": polling,
                "stream": self
                    .has_broadcast_notifications()
                    .then(|| self.url(&["notifications", "stream"])),
            }),
            _ => Value::Null,
        };
        Ok(json!({
            "language": language,
            "id": self.inner.id,
            "brandName": self.inner.brand_name,
            "brand": self.brand(),
            "primaryColor": self.inner.primary_color,
            "theme": self.theme(),
            "layout": {
                "sidebarCollapsible": self.inner.sidebar_collapsible,
                "topNavigation": self.inner.top_navigation,
                "unsavedChangesAlerts": self.inner.unsaved_changes_alerts,
            },
            "dashboardUrl": self.inner.path,
            "dashboardActive": active.is_none(),
            "navigation": navigation,
            "subNavigation": sub_navigation,
            "hooks": hooks,
            "searchUrl": resources
                .iter()
                .any(|resource| !resource.globally_searchable_attributes().is_empty())
                .then(|| self.url(&["search"])),
            "account": (self.has_login() && !viewer.is_guest()).then(|| json!({
                "name": viewer.name(),
                "email": viewer.email(),
                "profileUrl": self.url(&["profile"]),
                "logoutUrl": self.url(&["logout"]),
                "items": self.user_menu_items(viewer),
            })),
            "notifications": notifications,
            "tenant": crate::tenancy::menu(self, viewer).await?,
        }))
    }
}

impl PanelBuilder {
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.inner.id = id.into();
        self
    }

    /// The URL path, such as `/admin` or `/backoffice`.
    #[must_use]
    pub fn path(mut self, path: impl Into<String>) -> Self {
        let path = path.into();
        self.inner.path = format!("/{}", path.trim_matches('/'));
        self
    }

    #[must_use]
    pub fn brand_name(mut self, name: impl Into<String>) -> Self {
        self.inner.brand_name = name.into();
        self
    }

    /// A Tailwind palette name, such as `amber`, `indigo`, or `emerald`, or a hex color, such
    /// as `#0f766e`, whose lighter and darker shades PolyPanel mixes.
    #[must_use]
    pub fn primary_color(mut self, color: impl Into<String>) -> Self {
        self.inner.primary_color = color.into();
        self
    }

    /// Show an image instead of the brand name in the sidebar, the top bar, and the pages guests
    /// see, such as `/images/logo.svg`. Its height is 2rem; see [`brand_logo_height`](Self::brand_logo_height).
    #[must_use]
    pub fn brand_logo(mut self, url: impl Into<String>) -> Self {
        self.inner.brand.logo = Some(url.into());
        self
    }

    /// The logo to show in dark mode, such as a light version of [`brand_logo`](Self::brand_logo).
    #[must_use]
    pub fn dark_mode_brand_logo(mut self, url: impl Into<String>) -> Self {
        self.inner.brand.dark_logo = Some(url.into());
        self
    }

    /// The logo's height, as a CSS length such as `2.5rem`.
    #[must_use]
    pub fn brand_logo_height(mut self, height: impl Into<String>) -> Self {
        self.inner.brand.logo_height = Some(height.into());
        self
    }

    /// The icon browsers show in the tab, such as `/favicon.svg`.
    #[must_use]
    pub fn favicon(mut self, url: impl Into<String>) -> Self {
        self.inner.brand.favicon = Some(url.into());
        self
    }

    /// Let users fold the sidebar down to its icons on wide screens. The choice is kept in the
    /// browser.
    #[must_use]
    pub fn sidebar_collapsible_on_desktop(mut self) -> Self {
        self.inner.sidebar_collapsible = true;
        self
    }

    /// Put the navigation in the top bar instead of a sidebar, with each group as a menu. Small
    /// screens keep the menu button.
    #[must_use]
    pub fn top_navigation(mut self) -> Self {
        self.inner.top_navigation = true;
        self
    }

    /// Run each create, save, delete, restore, and action in a database transaction, with its
    /// lifecycle hooks: when a hook fails, nothing the request wrote is kept. A resource can opt
    /// out, or in on its own, with [`Resource::database_transactions`].
    #[must_use]
    pub fn database_transactions(mut self) -> Self {
        self.inner.database_transactions = true;
        self
    }

    /// Enable hybrid dynamic modules: published schemas in [`SchemaEngine`](crate::engine::SchemaEngine)
    /// are served alongside traditional code-defined [`Resource`]s in the same panel and sidebar.
    /// Traditional resources always take precedence over dynamic slugs.
    #[must_use]
    pub fn dynamic_modules(mut self, enabled: bool) -> Self {
        self.inner.dynamic_modules = enabled;
        self
    }

    /// Enable the Visual Module Builder Studio UI and API (`/builder`).
    /// Enabling the builder automatically enables `dynamic_modules(true)`.
    #[must_use]
    pub fn builder(mut self, enabled: bool) -> Self {
        self.inner.builder = enabled;
        if enabled {
            self.inner.dynamic_modules = true;
        }
        self
    }

    /// Provide a custom [`SchemaEngine`](crate::engine::SchemaEngine) for this panel's dynamic
    /// modules (for example, backed by [`MemoryDriver`](crate::engine::MemoryDriver) in tests).
    #[must_use]
    pub fn schema_engine(mut self, engine: Arc<crate::engine::SchemaEngine>) -> Self {
        self.inner.schema_engine = Some(engine);
        self
    }

    /// Ask before the user leaves a create or edit page, or the profile, with changes they
    /// haven't saved.
    #[must_use]
    pub fn unsaved_changes_alerts(mut self) -> Self {
        self.inner.unsaved_changes_alerts = true;
        self
    }

    /// Keep a new email address from the profile page until the user opens a link sent to it,
    /// so nobody can move an account to an address they don't own. Needs [`login`](Self::login)
    /// and a mailer.
    #[must_use]
    pub fn email_change_verification(mut self) -> Self {
        self.inner.email_change_verification = true;
        self
    }

    /// Add a link to the user menu, between the profile and signing out.
    #[must_use]
    pub fn user_menu_item(mut self, item: UserMenuItem) -> Self {
        self.inner.user_menu_items.push(item);
        self
    }

    /// Set the panel's font: a family from [Bunny Fonts](https://fonts.bunny.net), such as
    /// `Cairo` or `IBM Plex Sans Arabic`, which PolyPanel loads in weights 400 to 700.
    #[must_use]
    pub fn font(self, family: impl Into<String>) -> Self {
        let family = family.into();
        let slug = family.to_lowercase().split_whitespace().collect::<Vec<_>>().join("-");
        let url = format!("https://fonts.bunny.net/css?family={slug}:400,500,600,700&display=swap");
        self.font_url(family, url)
    }

    /// Set the panel's font to `family`, loaded by the stylesheet at `url`, such as one of yours
    /// in `public/`.
    #[must_use]
    pub fn font_url(mut self, family: impl Into<String>, url: impl Into<String>) -> Self {
        self.inner.theme.font = Some((family.into(), url.into()));
        self
    }

    /// Add a stylesheet to every page of the panel, after PolyPanel's own, such as `/css/brand.css`.
    /// A plugin can bring one to theme the panel.
    #[must_use]
    pub fn stylesheet(mut self, url: impl Into<String>) -> Self {
        let url = url.into();
        if !self.inner.theme.stylesheets.contains(&url) {
            self.inner.theme.stylesheets.push(url);
        }
        self
    }

    /// Set a CSS variable on every page of the panel, such as `("--radius-lg", "0.25rem")` for
    /// squarer cards, or `("--color-gray-50", "#f8fafc")`.
    #[must_use]
    pub fn css_variable(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let name = name.into();
        let value = value.into();
        self.inner.theme.variables.retain(|(existing, _)| *existing != name);
        self.inner.theme.variables.push((name, value));
        self
    }

    /// Serve routes of your own, or a plugin's, under the panel's path and behind its login,
    /// email verification, `can_access`, and tenant. Handlers take
    /// [`CurrentPanel`](crate::CurrentPanel) to know the panel:
    ///
    /// ```ignore
    /// panel.routes(|route| {
    ///     route.get("/blog/stats", blog::stats);
    /// })
    /// ```
    #[must_use]
    pub fn routes(mut self, routes: impl Fn(&mut laravel::routing::Router) + Send + Sync + 'static) -> Self {
        self.inner.routes.push(Arc::new(routes));
        self
    }

    /// Serve routes anyone reaches, logged in or not, under the panel's path, such as a webhook
    /// or a public feed.
    #[must_use]
    pub fn public_routes(mut self, routes: impl Fn(&mut laravel::routing::Router) + Send + Sync + 'static) -> Self {
        self.inner.public_routes.push(Arc::new(routes));
        self
    }

    /// The application's user type, which resources read from [`Viewer::user`] in their
    /// authorization checks and hooks.
    #[must_use]
    pub fn user<U: Authenticatable + serde::Serialize + Send + Sync + 'static>(mut self) -> Self {
        self.inner.user = Some(UserLoader::of::<U>());
        self
    }

    /// Serve the panel's own login page at `{path}/login`, a profile page, and a logout button,
    /// and send guests to the login page. Also sets the user type, as [`user`](Self::user) does.
    /// The profile page updates the `name`, `email`, and password of the user in the `users`
    /// table; see [`user_table`](Self::user_table).
    #[must_use]
    pub fn login<U: Authenticatable + serde::Serialize + Send + Sync + 'static>(mut self) -> Self {
        self.inner.login = Some(login::routes::<U>());
        self.inner.authenticated = true;
        self.user::<U>()
    }

    /// Show [database notifications](crate::notifications) under a bell in the top bar. The bell
    /// checks for new ones every 30 seconds; see [`database_notifications_polling`](Self::database_notifications_polling).
    /// Needs the panel's [`login`](Self::login), and the `notifications` table that
    /// `polypanel:notifications-table` writes a migration for.
    #[must_use]
    pub fn database_notifications(mut self) -> Self {
        self.inner.notifications.get_or_insert(Some(30));
        self
    }

    /// Push new notifications to open pages as they are saved, over a server-sent event stream
    /// at `/{panel}/notifications/stream`, instead of polling: the bell's badge updates and the
    /// notification shows as a toast. A notification saved by another process, such as a queue
    /// worker, arrives within a couple of seconds. When the stream can't connect, the bell polls
    /// as set with [`database_notifications_polling`](Self::database_notifications_polling).
    /// Turns on [`database_notifications`](Self::database_notifications).
    #[must_use]
    pub fn broadcast_notifications(mut self) -> Self {
        self.inner.notifications.get_or_insert(Some(30));
        self.inner.broadcast_notifications = true;
        self
    }

    /// How often the bell checks for new notifications, in seconds; `None` checks only when a
    /// page loads or the bell opens. Turns on [`database_notifications`](Self::database_notifications).
    #[must_use]
    pub fn database_notifications_polling(mut self, seconds: Option<u64>) -> Self {
        self.inner.notifications = Some(seconds.filter(|seconds| *seconds > 0));
        self
    }

    /// Let guests create an account at `{path}/register`, with a name, an email address, and a
    /// password. The new user is saved in the [`user_table`](Self::user_table) and signed in.
    /// Needs [`login`](Self::login).
    #[must_use]
    pub fn registration(mut self) -> Self {
        self.inner.registration = true;
        self
    }

    /// Add a "Forgot your password?" link to the login page, which emails a link to choose a new
    /// password. Needs [`login`](Self::login), a mailer, and a cache store every server shares.
    #[must_use]
    pub fn password_reset(mut self) -> Self {
        self.inner.password_reset = true;
        self
    }

    /// Require users to verify their email address before they use the panel: new users are
    /// emailed a link, and users whose `email_verified_at` is empty see a page that sends another.
    /// Needs [`login`](Self::login) and a mailer.
    #[must_use]
    pub fn email_verification(mut self) -> Self {
        self.inner.email_verification = true;
        self
    }

    /// Let users protect their account with an authenticator app (TOTP): they set it up on their
    /// profile page, get recovery codes, and then give a code after their password when they log
    /// in. Needs [`login`](Self::login), and the two columns `polypanel:mfa-table` adds to the users
    /// table.
    #[must_use]
    pub fn multi_factor_authentication(mut self) -> Self {
        self.inner.mfa.get_or_insert(false);
        self
    }

    /// As [`multi_factor_authentication`](Self::multi_factor_authentication), and users without an
    /// authenticator app are sent to their profile to set one up before they use the panel.
    #[must_use]
    pub fn require_multi_factor_authentication(mut self) -> Self {
        self.inner.mfa = Some(true);
        self
    }

    /// Let users turn on codes sent by email: once they do, logging in asks for a code from their
    /// inbox after the password. With [`multi_factor_authentication`](Self::multi_factor_authentication)
    /// too, users with both pick one at the challenge. Needs [`login`](Self::login), a mailer,
    /// and the `has_email_authentication` column `polypanel:mfa-table` adds to the users table.
    #[must_use]
    pub fn email_authentication(mut self) -> Self {
        self.inner.email_mfa = true;
        self
    }

    /// The users table and its key column, when they aren't `users` and `id`.
    #[must_use]
    pub fn user_table(mut self, table: impl Into<String>, key: impl Into<String>) -> Self {
        self.inner.user_table = table.into();
        self.inner.user_key = key.into();
        self
    }

    /// Scope the panel to tenants, such as teams: its URLs hold the tenant, users reach only the
    /// tenants they belong to, and its resources' tables only show the current tenant's rows.
    /// Needs a [`login`](Self::login). See [`tenancy`](crate::tenancy).
    #[must_use]
    pub fn tenant(mut self, tenancy: crate::tenancy::Tenancy) -> Self {
        self.inner.tenancy = Some(tenancy);
        self
    }

    /// Which logged-in users may use the panel, as staff only in an admin panel. Others are answered
    /// `403`, and the panel's login refuses them.
    #[must_use]
    pub fn can_access(mut self, access: impl Fn(&Viewer) -> bool + Send + Sync + 'static) -> Self {
        self.inner.access = Some(Arc::new(access));
        self
    }

    /// Resolve RBAC roles for a logged-in [`Viewer`] (used by Field-Level RBAC enforcement).
    #[must_use]
    pub fn resolve_roles(mut self, resolver: impl Fn(&Viewer) -> Vec<String> + Send + Sync + 'static) -> Self {
        self.inner.roles_resolver = Some(Arc::new(resolver));
        self
    }

    /// Require a logged-in user, through Laravel's `Authenticate` middleware.
    #[must_use]
    pub fn authenticated(mut self) -> Self {
        self.inner.authenticated = true;
        self
    }

    #[must_use]
    pub fn resource(mut self, resource: impl Resource) -> Self {
        self.inner.resources.push(Arc::new(resource));
        self
    }

    /// Add a [`Plugin`]: it registers its resources, pages, widgets, and the rest on this panel.
    ///
    /// # Panics
    ///
    /// When the panel already has a plugin with the same [`id`](Plugin::id).
    #[must_use]
    pub fn plugin(self, plugin: impl Plugin) -> Self {
        assert!(
            !self.inner.plugins.iter().any(|taken| taken.id() == plugin.id()),
            "the panel already has the `{}` plugin",
            plugin.id()
        );
        let plugin: Arc<dyn Plugin> = Arc::new(plugin);
        let mut panel = plugin.register(self);
        panel.inner.plugins.push(plugin);
        panel
    }

    /// Show a component at a place in the layout: a name registered in the browser, or a
    /// [`HookComponent`] with settings and the pages it shows on.
    ///
    /// ```ignore
    /// panel.render_hook(RenderHook::TopbarEnd, "store-status")
    ///     .render_hook(
    ///         RenderHook::ContentStart,
    ///         HookComponent::make("announcement").prop("message", "Sale ends Friday").only_on(["products"]),
    ///     )
    /// ```
    #[must_use]
    pub fn render_hook(mut self, hook: RenderHook, component: impl Into<HookComponent>) -> Self {
        self.inner.render_hooks.add(hook, component.into());
        self
    }

    /// The panel's language, such as `en` (the default) or `ar`.
    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.inner.locale = locale.into();
        self
    }

    /// The languages users may switch to from the language menu, as `["en", "ar"]`. PolyPanel ships
    /// Arabic; add others, and your own labels, with [`translations`](Self::translations).
    #[must_use]
    pub fn locales<L: Into<String>>(mut self, locales: impl IntoIterator<Item = L>) -> Self {
        self.inner.locales = locales.into_iter().map(Into::into).collect();
        self
    }

    /// Translations into `locale`, keyed by the English text, for your resources' labels or to
    /// change PolyPanel's own: `.translations("ar", [("Products", "المنتجات")])`.
    #[must_use]
    pub fn translations<K: Into<String>, V: Into<String>>(
        mut self,
        locale: impl Into<String>,
        pairs: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        self.inner.translations.add(
            locale.into(),
            pairs.into_iter().map(|(key, value)| (key.into(), value.into())),
        );
        self
    }

    /// Add a custom page, served at `/{panel}/{slug}`.
    #[must_use]
    pub fn page(mut self, page: impl CustomPage) -> Self {
        self.inner.pages.push(Arc::new(page));
        self
    }

    /// Add a [cluster](Cluster): resources and pages that return its slug from their `cluster`
    /// share one navigation item, and a sub-navigation of their own.
    #[must_use]
    pub fn cluster(mut self, cluster: Cluster) -> Self {
        self.inner.clusters.push(cluster);
        self
    }

    /// Add a link to the navigation.
    #[must_use]
    pub fn navigation_item(mut self, item: NavigationItem) -> Self {
        self.inner.navigation_items.push(item);
        self
    }

    /// The order of navigation groups, such as `["Shop", "Settings"]`. Groups left out come
    /// after these, by name.
    #[must_use]
    pub fn navigation_groups<G: Into<String>>(mut self, groups: impl IntoIterator<Item = G>) -> Self {
        self.inner.navigation_groups = groups.into_iter().map(Into::into).collect();
        self
    }

    #[must_use]
    pub fn widgets<W: Into<Widget>>(mut self, widgets: impl IntoIterator<Item = W>) -> Self {
        self.inner.widgets.extend(widgets.into_iter().map(Into::into));
        self
    }

    /// A form above the dashboard whose values narrow its widgets, such as a date range. Each
    /// widget reads them with `.filtered(|filters| ..)`, or a [`CustomWidget`](crate::widgets::CustomWidget)
    /// from its context. The values stay in the page's URL.
    #[must_use]
    pub fn dashboard_filters(mut self, fields: impl IntoIterator<Item = crate::forms::Field>) -> Self {
        self.inner.dashboard_filters.extend(fields);
        self
    }

    /// Add one dashboard widget: a [`Stat`](crate::widgets::Stat), a
    /// [`Chart`](crate::widgets::Chart), a [`TableWidget`](crate::widgets::TableWidget), or a
    /// [`CustomWidget`](crate::widgets::CustomWidget), which a plugin can add from its `register`.
    #[must_use]
    pub fn widget(mut self, widget: impl Into<Widget>) -> Self {
        self.inner.widgets.push(widget.into());
        self
    }

    /// # Panics
    ///
    /// When registration, password reset, or email verification is on without
    /// [`login`](Self::login).
    pub fn build(self) -> Panel {
        let inner = &self.inner;
        assert!(
            inner.login.is_some()
                || !(inner.registration
                    || inner.password_reset
                    || inner.email_verification
                    || inner.mfa.is_some()
                    || inner.email_mfa),
            "registration, password reset, email verification, and multi-factor authentication need the panel's login: call `.login::<User>()`"
        );
        assert!(
            inner.login.is_some() || inner.notifications.is_none(),
            "database notifications need the panel's login: call `.login::<User>()`"
        );
        for resource in &inner.resources {
            if let Some(cluster) = resource.cluster() {
                assert!(
                    inner.clusters.iter().any(|known| known.slug == cluster),
                    "the resource `{}` is in the cluster `{cluster}`, which the panel doesn't have: call `.cluster(Cluster::make(\"{cluster}\"))`",
                    resource.slug()
                );
            }
            if let Some(parent) = resource.parent() {
                let found = inner.resources.iter().find(|known| known.slug() == parent.resource());
                assert!(
                    found.is_some_and(|parent| parent.parent().is_none()),
                    "the resource `{}` is nested under `{}`, which the panel doesn't have as a resource of its own",
                    resource.slug(),
                    parent.resource()
                );
            }
        }
        for page in &inner.pages {
            if let Some(cluster) = page.cluster() {
                assert!(
                    inner.clusters.iter().any(|known| known.slug == cluster),
                    "the page `{}` is in the cluster `{cluster}`, which the panel doesn't have",
                    page.slug()
                );
            }
        }
        Panel {
            inner: Arc::new(self.inner),
        }
    }
}
