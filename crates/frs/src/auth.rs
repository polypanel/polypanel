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
type LoadFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Option<Erased>>> + Send + 'a>>;

/// Loads the logged-in user of the type the panel was given with
/// [`PanelBuilder::user`](crate::panel::PanelBuilder::user).
#[derive(Clone)]
pub(crate) struct UserLoader(Arc<dyn for<'a> Fn(&'a Request) -> LoadFuture<'a> + Send + Sync>);

impl UserLoader {
    pub fn of<U: Authenticatable + Send + Sync + 'static>() -> Self {
        Self(Arc::new(|request| {
            Box::pin(async move {
                let user = request.user::<U>().await?;
                Ok(user.map(|user| Arc::new(user) as Erased))
            })
        }))
    }

    pub async fn load(&self, request: &Request) -> laravel::Result<Viewer> {
        Ok(Viewer((self.0)(request).await?))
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
pub struct Viewer(Option<Erased>);

impl Viewer {
    /// The logged-in user, or `None` for a guest, a panel without a user type, or another type.
    pub fn user<U: 'static>(&self) -> Option<&U> {
        self.0.as_deref()?.downcast_ref::<U>()
    }

    /// Whether nobody is logged in (or the panel has no user type).
    pub fn is_guest(&self) -> bool {
        self.0.is_none()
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
