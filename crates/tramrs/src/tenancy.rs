//! Multi-tenancy: a panel whose records belong to tenants, such as teams or stores.
//!
//! A panel with [`PanelBuilder::tenant`](crate::PanelBuilder::tenant) serves everything under the
//! tenant's slug, as `/workspace/cairo/tasks`. Users belong to tenants through a pivot table, and
//! only reach the tenants they belong to. Every resource table of the panel is scoped to the
//! current tenant: lists, record pages, updates, deletes, widgets, exports, and relationship
//! options only see its rows, and new rows get its key.
//!
//! ```ignore
//! Panel::make()
//!     .id("workspace")
//!     .path("/workspace")
//!     .login::<User>()
//!     .tenant(Tenancy::make("teams"))   // teams.slug in URLs, team_user, tasks.team_id
//!     .resource(TaskResource)
//! ```

use laravel::db::{Value as DbValue, Values, col};
use laravel::http::{Middleware, Next, Response};
use laravel::prelude::*;
use laravel::str::Str;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::panel::{CurrentPanel, Panel};
use crate::record::{self, Record};

/// The context key that holds the request's tenant.
const KEY: &str = "tram.tenant";

/// How a panel's tenants are stored: their table, the column in their URLs, and how users and
/// records belong to them.
#[derive(Clone, Debug)]
pub struct Tenancy {
    pub(crate) table: String,
    slug: String,
    title: String,
    ownership: String,
    pivot: String,
    pivot_user: String,
    pivot_tenant: String,
    label: String,
}

impl Tenancy {
    /// Tenants stored in `table`, such as `teams`. By default their `slug` column is in URLs and
    /// their `name` is shown; users belong to them through `team_user` (`user_id`, `team_id`);
    /// and records through their `team_id` column.
    pub fn make(table: impl Into<String>) -> Self {
        let table = table.into();
        let singular = table.singular();
        Self {
            slug: "slug".into(),
            title: "name".into(),
            ownership: format!("{singular}_id"),
            pivot: format!("{singular}_user"),
            pivot_user: "user_id".into(),
            pivot_tenant: format!("{singular}_id"),
            label: crate::headline(&singular),
            table,
        }
    }

    /// The column whose value is in URLs. Defaults to `slug`.
    #[must_use]
    pub fn slug_attribute(mut self, column: impl Into<String>) -> Self {
        self.slug = column.into();
        self
    }

    /// The column shown in the tenant menu. Defaults to `name`.
    #[must_use]
    pub fn title_attribute(mut self, column: impl Into<String>) -> Self {
        self.title = column.into();
        self
    }

    /// The column of each scoped table that holds its tenant's key. Defaults to `team_id` for
    /// `teams`.
    #[must_use]
    pub fn ownership(mut self, column: impl Into<String>) -> Self {
        self.ownership = column.into();
        self
    }

    /// The pivot table between users and tenants, with its user and tenant columns.
    #[must_use]
    pub fn members(mut self, table: impl Into<String>, user: impl Into<String>, tenant: impl Into<String>) -> Self {
        self.pivot = table.into();
        self.pivot_user = user.into();
        self.pivot_tenant = tenant.into();
        self
    }

    /// What a tenant is called in the tenant menu, such as "Team". Defaults to the table's name.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// The tenants `user` belongs to, by title.
    pub async fn tenants_of(&self, user: &Value) -> laravel::Result<Vec<Map<String, Value>>> {
        let Some(user) = record::key_value(user) else {
            return Ok(Vec::new());
        };
        let rows = laravel::db::table(self.table.clone())
            .join(
                self.pivot.clone(),
                col(format!("{}.{}", self.pivot, self.pivot_tenant)).eq(col(format!("{}.id", self.table))),
            )
            .filter(col(format!("{}.{}", self.pivot, self.pivot_user)).eq(user))
            .select([col(format!("{}.*", self.table))])
            .order_by(col(format!("{}.{}", self.table, self.title)))
            .get::<Record>()
            .await?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    fn slug_of(&self, tenant: &Map<String, Value>) -> String {
        match tenant.get(&self.slug) {
            Some(Value::String(slug)) => slug.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        }
    }

    fn title_of(&self, tenant: &Map<String, Value>) -> String {
        tenant
            .get(&self.title)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    }
}

/// The tenant a request or a queued job is for.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Tenant {
    /// The tenant's key.
    pub id: Value,
    /// Its value in URLs.
    pub slug: String,
    /// Its title, as its name.
    pub name: String,
    /// The tenant's row.
    pub record: Map<String, Value>,
    /// The column of scoped tables that holds the tenant's key.
    ownership: String,
    /// The tables scoped to the tenant.
    scoped: Vec<String>,
}

impl Tenant {
    /// Whether rows of `table` belong to tenants.
    pub(crate) fn scopes(&self, table: &str) -> bool {
        self.scoped.iter().any(|scoped| scoped == table)
    }

    /// The column that holds the tenant's key, and the key.
    pub(crate) fn ownership(&self) -> (&str, DbValue<'static>) {
        (
            &self.ownership,
            record::key_value(&self.id).unwrap_or(DbValue::BigInteger(None)),
        )
    }
}

/// The current request's or job's tenant, in a tenant panel.
pub fn current() -> Option<Tenant> {
    laravel::context::get_hidden(KEY)
}

/// Make `tenant` the current one, for code outside a request, such as a console command or a
/// test. `None` leaves no tenant.
pub fn set(tenant: Option<&Tenant>) {
    match tenant {
        Some(tenant) => laravel::context::add_hidden(KEY, tenant),
        None => laravel::context::forget_hidden(KEY),
    }
}

/// `values` with the current tenant's key, when `table` is scoped to it.
pub(crate) fn owned(values: Values, table: &str) -> Values {
    // And with a nested resource's parent record's key.
    let values = crate::structure::owned(values, table);
    match current() {
        Some(tenant) if tenant.scopes(table) => {
            let (column, key) = tenant.ownership();
            values.set(column, key)
        }
        _ => values,
    }
}

/// The tenant with the slug `slug`, if `user` belongs to it.
async fn find(panel: &Panel, tenancy: &Tenancy, slug: &str, user: &Value) -> laravel::Result<Option<Tenant>> {
    let Some(user) = record::key_value(user) else {
        return Ok(None);
    };
    let Some(Record(tenant)) = laravel::db::table(tenancy.table.clone())
        .filter(col(tenancy.slug.clone()).eq(slug.to_owned()))
        .first::<Record>()
        .await?
    else {
        return Ok(None);
    };
    let id = tenant.get("id").cloned().unwrap_or(Value::Null);
    let member = laravel::db::table(tenancy.pivot.clone())
        .filter(col(tenancy.pivot_user.clone()).eq(user))
        .filter(col(tenancy.pivot_tenant.clone()).eq(record::key_value(&id).unwrap_or(DbValue::BigInteger(None))))
        .exists()
        .await?;
    if !member {
        return Ok(None);
    }
    Ok(Some(Tenant {
        slug: tenancy.slug_of(&tenant),
        name: tenancy.title_of(&tenant),
        id,
        record: tenant,
        ownership: tenancy.ownership.clone(),
        scoped: panel
            .resources()
            .iter()
            .filter(|resource| resource.scoped_to_tenant())
            .map(|resource| resource.model_table().to_owned())
            .collect(),
    }))
}

/// Makes the tenant in the URL the current one, or answers `404` when the user doesn't belong to
/// it.
pub(crate) struct TenantScope {
    pub panel: Panel,
}

impl Middleware for TenantScope {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let tenancy = self.panel.tenancy().or_abort(404)?;
        let rest = request
            .path()
            .strip_prefix(self.panel.path())
            .unwrap_or_default()
            .trim_start_matches('/');
        let slug = rest.split('/').next().unwrap_or_default().to_owned();
        let viewer = self.panel.viewer(&request).await?;
        let user = viewer.id().cloned().unwrap_or(Value::Null);
        let tenant = find(&self.panel, tenancy, &slug, &user).await?.or_abort(404)?;
        laravel::context::add("tenant", &tenant.slug);
        set(Some(&tenant));
        Ok(next.run(request).await)
    }
}

/// `GET /{panel}`: the user's first tenant, or `403` when they belong to none.
pub async fn choose(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    let tenancy = panel.tenancy().or_abort(404)?;
    let viewer = panel.viewer(&request).await?;
    let user = viewer.id().cloned().unwrap_or(Value::Null);
    let first = tenancy.tenants_of(&user).await?.into_iter().next().or_abort(403)?;
    Ok(Redirect::to(format!("{}/{}", panel.path(), tenancy.slug_of(&first))))
}

/// The tenant menu's props: the current tenant, and every tenant the viewer belongs to.
pub(crate) async fn menu(panel: &Panel, viewer: &crate::auth::Viewer) -> laravel::Result<Value> {
    let (Some(tenancy), Some(current)) = (panel.tenancy(), current()) else {
        return Ok(Value::Null);
    };
    let user = viewer.id().cloned().unwrap_or(Value::Null);
    let tenants: Vec<Value> = tenancy
        .tenants_of(&user)
        .await?
        .iter()
        .map(|tenant| {
            let slug = tenancy.slug_of(tenant);
            json!({
                "name": tenancy.title_of(tenant),
                "url": format!("{}/{slug}", panel.path()),
                "current": slug == current.slug,
            })
        })
        .collect();
    Ok(json!({
        "label": panel.translate(viewer.locale(), &tenancy.label, &[]),
        "name": current.name,
        "url": format!("{}/{}", panel.path(), current.slug),
        "tenants": tenants,
    }))
}
