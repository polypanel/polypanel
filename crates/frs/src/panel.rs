//! A panel: a set of resources and widgets served under one path, such as `/admin`.

use std::sync::Arc;

use serde_json::{Value, json};

use laravel::auth::Authenticatable;
use laravel::prelude::Request;

use crate::auth::{UserLoader, Viewer};
use crate::login::{self, Routes};
use crate::resource::Resource;
use crate::widgets::Widget;

/// The panel's configuration, shared by every request through `Inject<Panel>`.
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
    user_table: String,
    user_key: String,
    resources: Vec<Arc<dyn Resource>>,
    widgets: Vec<Widget>,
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
                user_table: "users".into(),
                user_key: "id".into(),
                resources: Vec::new(),
                widgets: Vec::new(),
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

    pub fn requires_authentication(&self) -> bool {
        self.inner.authenticated
    }

    pub fn brand_name(&self) -> &str {
        &self.inner.brand_name
    }

    pub fn primary_color(&self) -> &str {
        &self.inner.primary_color
    }

    /// Whether the panel serves its own login, logout, and profile pages.
    pub fn has_login(&self) -> bool {
        self.inner.login.is_some()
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

    pub fn resource(&self, slug: &str) -> Option<&Arc<dyn Resource>> {
        self.inner.resources.iter().find(|resource| resource.slug() == slug)
    }

    pub(crate) fn url(&self, segments: &[&str]) -> String {
        let mut url = self.inner.path.clone();
        for segment in segments {
            url.push('/');
            url.push_str(segment);
        }
        url
    }

    /// The user viewing the panel, read with the type given to [`PanelBuilder::user`].
    pub async fn viewer(&self, request: &Request) -> laravel::Result<Viewer> {
        match &self.inner.user {
            Some(loader) => loader.load(request).await,
            None => Ok(Viewer::default()),
        }
    }

    /// The props every panel page receives: branding, and navigation to the resources `viewer`
    /// may list.
    pub(crate) fn shell(&self, active: Option<&str>, viewer: &Viewer) -> Value {
        let mut resources: Vec<&Arc<dyn Resource>> = self
            .inner
            .resources
            .iter()
            .filter(|resource| resource.can_view_any(viewer))
            .collect();
        resources.sort_by_key(|resource| {
            (
                resource.navigation_group().map(str::to_owned),
                resource.navigation_sort(),
            )
        });

        let navigation: Vec<Value> = resources
            .iter()
            .map(|resource| {
                let slug = resource.slug();
                json!({
                    "label": resource.plural_model_label(),
                    "icon": resource.navigation_icon(),
                    "group": resource.navigation_group(),
                    "url": self.url(&[&slug]),
                    "active": active == Some(slug.as_str()),
                })
            })
            .collect();

        json!({
            "id": self.inner.id,
            "brandName": self.inner.brand_name,
            "primaryColor": self.inner.primary_color,
            "dashboardUrl": self.inner.path,
            "dashboardActive": active.is_none(),
            "navigation": navigation,
            "searchUrl": resources
                .iter()
                .any(|resource| !resource.globally_searchable_attributes().is_empty())
                .then(|| self.url(&["search"])),
            "account": (self.has_login() && !viewer.is_guest()).then(|| json!({
                "name": viewer.name(),
                "email": viewer.email(),
                "profileUrl": self.url(&["profile"]),
                "logoutUrl": self.url(&["logout"]),
            })),
        })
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

    /// A Tailwind palette name, such as `amber`, `indigo`, or `emerald`.
    #[must_use]
    pub fn primary_color(mut self, color: impl Into<String>) -> Self {
        self.inner.primary_color = color.into();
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

    /// The users table and its key column, when they aren't `users` and `id`.
    #[must_use]
    pub fn user_table(mut self, table: impl Into<String>, key: impl Into<String>) -> Self {
        self.inner.user_table = table.into();
        self.inner.user_key = key.into();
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

    #[must_use]
    pub fn widgets<W: Into<Widget>>(mut self, widgets: impl IntoIterator<Item = W>) -> Self {
        self.inner.widgets.extend(widgets.into_iter().map(Into::into));
        self
    }

    /// Add one dashboard widget: a [`Stat`](crate::widgets::Stat), a
    /// [`Chart`](crate::widgets::Chart), or a [`TableWidget`](crate::widgets::TableWidget).
    #[must_use]
    pub fn widget(mut self, widget: impl Into<Widget>) -> Self {
        self.inner.widgets.push(widget.into());
        self
    }

    pub fn build(self) -> Panel {
        Panel {
            inner: Arc::new(self.inner),
        }
    }
}
