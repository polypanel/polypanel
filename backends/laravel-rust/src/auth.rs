//! Who is looking at the panel, for authorization checks in resources and actions.

use std::any::Any;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::auth::Authenticatable;
use laravel::prelude::Request;

/// A future returned by a resource's lifecycle hooks.
pub type HookFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<()>> + Send + 'a>>;

/// A hook that does nothing, the default of every lifecycle hook.
pub fn done<'a>() -> HookFuture<'a> {
    Box::pin(async { Ok(()) })
}

type Erased = Arc<dyn Any + Send + Sync>;
type LoadFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Viewer>> + Send + 'a>>;

/// Loads the logged-in user of the type the panel was given with
/// [`PanelBuilder::user`](crate::panel::PanelBuilder::user).
#[derive(Clone)]
pub(crate) struct UserLoader(Arc<dyn for<'a> Fn(&'a Request) -> LoadFuture<'a> + Send + Sync>);

impl UserLoader {
    pub fn of<U: Authenticatable + serde::Serialize + Send + Sync + 'static>() -> Self {
        Self(Arc::new(|request| {
            Box::pin(async move {
                let Some(user) = request.user::<U>().await? else {
                    return Ok(Viewer::default());
                };
                Ok(Viewer::of(user))
            })
        }))
    }

    pub async fn load(&self, request: &Request) -> laravel::Result<Viewer> {
        (self.0)(request).await
    }
}

/// The user viewing the panel, or a guest. Read it with [`user`](Self::user), using the type
/// the panel was given with [`PanelBuilder::user`](crate::panel::PanelBuilder::user):
///
/// ```ignore
/// fn can_delete(&self, viewer: &Viewer, _record: &Map<String, Value>) -> bool {
///     viewer.user::<User>().is_some_and(|user| user.is_admin)
/// }
/// ```
#[derive(Clone, Default)]
pub struct Viewer {
    /// The user's ID, as JSON, for the email verification check.
    pub(crate) id: Option<serde_json::Value>,
    user: Option<Erased>,
    name: Option<String>,
    email: Option<String>,
    pub(crate) roles: Vec<String>,
    pub(crate) locale: String,
}

impl Viewer {
    /// The viewer for a logged-in `user`.
    pub(crate) fn of<U: Authenticatable + serde::Serialize + Send + Sync + 'static>(user: U) -> Self {
        let fields = serde_json::to_value(&user).unwrap_or_default();
        let text = |name: &str| fields.get(name).and_then(|value| value.as_str()).map(str::to_owned);
        let mut roles = Vec::new();
        if let Some(arr) = fields.get("roles").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(s) = item.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    roles.push(s.to_owned());
                } else if let Some(s) = item
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    roles.push(s.to_owned());
                }
            }
        }
        if let Some(role) = fields
            .get("role")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            && !roles.iter().any(|r| r == role)
        {
            roles.push(role.to_owned());
        }
        Viewer {
            id: serde_json::to_value(user.auth_id()).ok(),
            user: Some(Arc::new(user) as Erased),
            name: text("name"),
            email: text("email"),
            roles,
            locale: String::new(),
        }
    }
}

impl Viewer {
    /// The logged-in user, or `None` for a guest, a panel without a user type, or another type.
    pub fn user<U: 'static>(&self) -> Option<&U> {
        self.user.as_deref()?.downcast_ref::<U>()
    }

    /// The logged-in user's key, such as their `id`, or `None` for a guest: who
    /// [`Notification::send_to`](crate::notifications::Notification::send_to) takes.
    pub fn id(&self) -> Option<&serde_json::Value> {
        self.id.as_ref()
    }

    /// Whether nobody is logged in (or the panel has no user type).
    /// The tenant the viewer is working in, in a [tenant panel](crate::tenancy).
    pub fn tenant(&self) -> Option<crate::tenancy::Tenant> {
        crate::tenancy::current()
    }

    pub fn is_guest(&self) -> bool {
        self.user.is_none()
    }

    /// The user's `name` field, shown in the panel's user menu.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The language the panel is shown in for this viewer, such as `en` or `ar`.
    pub fn locale(&self) -> &str {
        if self.locale.is_empty() { "en" } else { &self.locale }
    }

    /// The user's `email` field, shown in the panel's user menu.
    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    /// RBAC roles resolved for this viewer (used by Field-Level RBAC enforcement).
    pub fn roles(&self) -> &[String] {
        &self.roles
    }
}

impl fmt::Debug for Viewer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Viewer")
            .field("guest", &self.is_guest())
            .finish()
    }
}
