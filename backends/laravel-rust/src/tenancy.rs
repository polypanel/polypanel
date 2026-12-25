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
//!
//! A tenancy can also let users [register](Tenancy::registration) new tenants, edit the current
//! one on its [profile](Tenancy::profile) page, reach each tenant on [its own
//! domain](Tenancy::domain_attribute), and send tenants without a subscription to
//! [billing](Tenancy::billing).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db::{Value as DbValue, Values, col};
use laravel::http::{Middleware, Next, Response};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Str;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::panel::{CurrentPanel, Panel};
use crate::record::{self, Record};

/// The context key that holds the request's tenant.
const KEY: &str = "polypanel.tenant";

/// The path, after the panel's, of the page where users register a new tenant.
pub(crate) const REGISTER: &str = "tenants";
/// The path, after the tenant's, of the page where users edit the current tenant.
pub(crate) const PROFILE: &str = "tenant-profile";

/// What [`TenantBilling::is_subscribed`] returns.
pub type SubscribedFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<bool>> + Send + 'a>>;

/// Where a panel's tenants pay, and whether they have: set with [`Tenancy::billing`].
///
/// ```ignore
/// struct Billing;
///
/// impl TenantBilling for Billing {
///     fn is_subscribed<'a>(&'a self, tenant: &'a Tenant) -> SubscribedFuture<'a> {
///         Box::pin(async move { Ok(tenant.record["plan"] != "expired") })
///     }
///
///     fn billing_url(&self, tenant: &Tenant) -> String {
///         format!("https://billing.example.com/teams/{}", tenant.slug)
///     }
/// }
/// ```
pub trait TenantBilling: Send + Sync + 'static {
    /// Whether `tenant` has a subscription. Only asked when the panel
    /// [requires one](Tenancy::requires_subscription).
    fn is_subscribed<'a>(&'a self, tenant: &'a Tenant) -> SubscribedFuture<'a>;

    /// Where `tenant` manages its subscription: linked from the tenant menu, and where tenants
    /// without a subscription are sent.
    fn billing_url(&self, tenant: &Tenant) -> String;
}

#[derive(Clone)]
struct Billing(Arc<dyn TenantBilling>);

impl std::fmt::Debug for Billing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("TenantBilling")
    }
}

/// Storage isolation strategy for PolyPanel Multi-Tenancy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TenancyMode {
    /// All tenants share one database, isolated by row-level ownership / `tenant_id` columns.
    #[default]
    SingleDatabase,
    /// Each tenant gets its own isolated database connection switched per request/task via
    /// `laravel::db::using_connection`, while the landlord DB stores central tenants & users.
    MultiDatabase,
}

impl TenancyMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SingleDatabase => "single_database",
            Self::MultiDatabase => "multi_database",
        }
    }
}

/// Resolves a dedicated `(connection_name, ConnectionConfig)` for each tenant in
/// [`TenancyMode::MultiDatabase`].
pub trait TenantDatabaseResolver: Send + Sync + 'static {
    fn resolve(&self, tenant: &Tenant) -> laravel::Result<(String, laravel::config::database::ConnectionConfig)>;
}

/// Built-in [`TenantDatabaseResolver`] that reads a database URL (SQLite, PostgreSQL, or MySQL)
/// from a column on the tenant row (defaults to `"database"`).
#[derive(Clone, Debug)]
pub struct DatabaseUrlColumnResolver {
    column: String,
}

impl DatabaseUrlColumnResolver {
    pub fn new(column: impl Into<String>) -> Self {
        Self { column: column.into() }
    }
}

impl TenantDatabaseResolver for DatabaseUrlColumnResolver {
    fn resolve(&self, tenant: &Tenant) -> laravel::Result<(String, laravel::config::database::ConnectionConfig)> {
        let url = tenant
            .record
            .get(&self.column)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                laravel::Error::msg(format!(
                    "tenant `{}` is missing a database URL in column `{}`",
                    tenant.slug, self.column
                ))
            })?;
        let safe_slug: String = tenant
            .slug
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let conn_name = format!("polypanel_tenant_{safe_slug}");
        Ok((conn_name, laravel::config::database::ConnectionConfig::new(url)))
    }
}

#[derive(Clone)]
struct DatabaseResolver(Arc<dyn TenantDatabaseResolver>);

impl std::fmt::Debug for DatabaseResolver {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("TenantDatabaseResolver")
    }
}

/// How a panel's tenants are stored: their table, the column in their URLs, their isolation mode
/// (Single-Database or Multi-Database), and how users and records belong to them.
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
    mode: TenancyMode,
    landlord_connection: Option<String>,
    database_resolver: Option<DatabaseResolver>,
    registration: bool,
    profile: bool,
    domain: Option<String>,
    billing: Option<Billing>,
    requires_subscription: bool,
}

impl Tenancy {
    /// Tenants stored in `table`, such as `teams`. By default their `slug` column is in URLs and
    /// their `name` is shown; users belong to them through `team_user` (`user_id`, `team_id`);
    /// and records through their `team_id` column in Single-Database mode.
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
            mode: TenancyMode::SingleDatabase,
            landlord_connection: None,
            database_resolver: None,
            registration: false,
            profile: false,
            domain: None,
            billing: None,
            requires_subscription: false,
        }
    }

    /// Use shared Single-Database multi-tenancy with row-level `tenant_id` / ownership isolation.
    #[must_use]
    pub fn single_database(mut self) -> Self {
        self.mode = TenancyMode::SingleDatabase;
        self.database_resolver = None;
        self
    }

    /// Use Multi-Database multi-tenancy where each tenant resolves its own dedicated DB connection.
    #[must_use]
    pub fn multi_database(mut self, resolver: impl TenantDatabaseResolver) -> Self {
        self.mode = TenancyMode::MultiDatabase;
        self.database_resolver = Some(DatabaseResolver(Arc::new(resolver)));
        self
    }

    /// Convenience for Multi-Database multi-tenancy reading a database URL (e.g. `sqlite://...`,
    /// `postgres://...`, `mysql://...`) from `column` on the tenant row.
    #[must_use]
    pub fn multi_database_url_column(self, column: impl Into<String>) -> Self {
        self.multi_database(DatabaseUrlColumnResolver::new(column))
    }

    /// Set the central landlord database connection holding tenants, pivot memberships, and users.
    #[must_use]
    pub fn landlord_connection(mut self, name: impl Into<String>) -> Self {
        self.landlord_connection = Some(name.into());
        self
    }

    pub fn mode(&self) -> TenancyMode {
        self.mode
    }

    pub fn is_single_database(&self) -> bool {
        self.mode == TenancyMode::SingleDatabase
    }

    pub fn is_multi_database(&self) -> bool {
        self.mode == TenancyMode::MultiDatabase
    }

    /// Resolve the landlord connection name (falling back to the current active tenant's landlord
    /// or the application's default connection).
    pub fn resolved_landlord_connection(&self) -> String {
        if let Some(name) = &self.landlord_connection {
            return name.clone();
        }
        if let Some(active) = current()
            && !active.landlord_connection.is_empty()
        {
            return active.landlord_connection;
        }
        laravel::db::manager().default_connection_name()
    }

    fn landlord_table(&self, table: &str) -> laravel::db::Builder {
        laravel::db::table(table.to_owned()).connection(self.resolved_landlord_connection())
    }

    /// Run `future` scoped to `tenant` (switching DB connection in Multi-Database mode, and setting
    /// `tenancy::current()` cleanly for both Single-DB and Multi-DB modes).
    pub async fn run_for_tenant<F: Future>(&self, tenant: &Tenant, future: F) -> laravel::Result<F::Output> {
        let prev = current();
        let mut active = tenant.clone();
        active.mode = self.mode;
        active.landlord_connection = self.resolved_landlord_connection();

        let output = if self.is_multi_database() {
            let resolver = self
                .database_resolver
                .as_ref()
                .ok_or_else(|| laravel::Error::msg("multi_database tenancy requires a TenantDatabaseResolver"))?;
            let (conn_name, config) = resolver.0.resolve(&active)?;
            ensure_tenant_connection(&conn_name, config);
            active.database_connection = Some(conn_name.clone());
            set(Some(&active));
            laravel::db::using_connection(conn_name, future).await
        } else {
            set(Some(&active));
            future.await
        };

        set(prev.as_ref());
        Ok(output)
    }

    /// Let users create tenants, at `/{panel}/tenants/register`: they give a name and a slug,
    /// and become the new tenant's first member. Users who belong to no tenant are sent there
    /// instead of being turned away, and the tenant menu links to it.
    #[must_use]
    pub fn registration(mut self) -> Self {
        self.registration = true;
        self
    }

    /// Let members edit the current tenant's name and slug, at
    /// `/{panel}/{tenant}/tenant-profile`, linked from the tenant menu.
    #[must_use]
    pub fn profile(mut self) -> Self {
        self.profile = true;
        self
    }

    /// The column that holds each tenant's own domain, such as `cairo.example.com`. A tenant
    /// with a domain is only served on it, a domain answers for its own tenant only, and the
    /// panel's path on a tenant's domain opens that tenant. Tenants without one are served on
    /// any domain that isn't another tenant's.
    #[must_use]
    pub fn domain_attribute(mut self, column: impl Into<String>) -> Self {
        self.domain = Some(column.into());
        self
    }

    /// Where tenants pay: the tenant menu links to [`TenantBilling::billing_url`].
    #[must_use]
    pub fn billing(mut self, billing: impl TenantBilling) -> Self {
        self.billing = Some(Billing(Arc::new(billing)));
        self
    }

    /// Send tenants without a subscription to their billing page before they use the panel.
    /// Needs [`billing`](Self::billing).
    #[must_use]
    pub fn requires_subscription(mut self) -> Self {
        self.requires_subscription = true;
        self
    }

    /// Whether users can register tenants.
    pub fn has_registration(&self) -> bool {
        self.registration
    }

    /// Whether members can edit the current tenant.
    pub fn has_profile(&self) -> bool {
        self.profile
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

    /// The tenants `user` belongs to, by title (always queried on the landlord connection).
    pub async fn tenants_of(&self, user: &Value) -> laravel::Result<Vec<Map<String, Value>>> {
        let Some(user) = record::key_value(user) else {
            return Ok(Vec::new());
        };
        let rows = self
            .landlord_table(&self.table)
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

    fn domain_of<'a>(&self, tenant: &'a Map<String, Value>) -> Option<&'a str> {
        let column = self.domain.as_ref()?;
        tenant
            .get(column)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|domain| !domain.is_empty())
    }

    /// Whether `host` is a tenant's own domain, other than the tenant with the key `except`.
    async fn domain_taken(&self, host: &str, except: &Value) -> laravel::Result<bool> {
        let Some(column) = &self.domain else {
            return Ok(false);
        };
        let mut query = self
            .landlord_table(&self.table)
            .filter(col(column.clone()).eq(host.to_lowercase()));
        if let Some(key) = record::key_value(except) {
            query = query.filter(col("id").ne(key));
        }
        query.exists().await
    }

    /// Where `tenant` is: its path in the panel, on its own domain when it has one, as
    /// `//cairo.example.com/workspace/cairo`.
    fn url_of(&self, panel: &Panel, tenant: &Map<String, Value>) -> String {
        let path = format!("{}/{}", panel.path(), self.slug_of(tenant));
        match self.domain_of(tenant) {
            Some(domain) => format!("//{domain}{path}"),
            None => path,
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
    /// Isolation mode (Single-Database or Multi-Database).
    #[serde(default)]
    pub mode: TenancyMode,
    /// Active database connection name in [`TenancyMode::MultiDatabase`].
    #[serde(default)]
    pub database_connection: Option<String>,
    /// Central landlord database connection name.
    #[serde(default)]
    pub landlord_connection: String,
    /// The column of scoped tables that holds the tenant's key.
    ownership: String,
    /// The tables scoped to the tenant.
    scoped: Vec<String>,
    /// The tables of resources that every tenant shares.
    #[serde(default)]
    shared: Vec<String>,
}

impl Tenant {
    /// Whether this tenant uses Single-Database row-level isolation.
    pub fn is_single_database(&self) -> bool {
        self.mode == TenancyMode::SingleDatabase
    }

    /// Whether this tenant uses a dedicated per-tenant database connection.
    pub fn is_multi_database(&self) -> bool {
        self.mode == TenancyMode::MultiDatabase
    }

    /// The tenant's ID normalized as a string (for `dynamic_records.tenant_id` / `polypanel_schemas.tenant_id`).
    pub fn id_string(&self) -> Option<String> {
        match &self.id {
            Value::Null => None,
            Value::String(s) if !s.is_empty() => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            other => Some(other.to_string()),
        }
    }

    /// Whether rows of `table` require a row-level ownership `WHERE` filter.
    /// In Multi-Database mode, the entire database belongs exclusively to this tenant.
    pub(crate) fn scopes(&self, table: &str) -> bool {
        self.is_single_database() && self.scoped.iter().any(|scoped| scoped == table)
    }

    /// Whether rows of `table` belong to this tenant, for a table that may have no resource: it
    /// has the ownership column, and no resource shares it with every tenant.
    pub(crate) async fn owns_rows_of(&self, table: &str) -> laravel::Result<bool> {
        if self.scopes(table) {
            return Ok(true);
        }
        if !self.is_single_database() || self.shared.iter().any(|shared| shared == table) {
            return Ok(false);
        }
        let columns = laravel::db::default_connection()?
            .schema()
            .columns(table.to_owned())
            .await?;
        Ok(columns.iter().any(|column| column.name == self.ownership))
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

/// Run `future` on the landlord's connection when the current tenant has its own database, such as
/// to queue a job where workers look for it.
pub(crate) async fn on_landlord<F: Future>(future: F) -> F::Output {
    match current() {
        Some(tenant) if tenant.is_multi_database() && !tenant.landlord_connection.is_empty() => {
            laravel::db::using_connection(tenant.landlord_connection, future).await
        }
        _ => future.await,
    }
}

/// Run the work of a job that `panel` queued on the database of the tenant it was queued for. The
/// job's context brings the tenant back, but not its connection.
pub(crate) async fn in_job<F: Future<Output = laravel::Result<()>>>(panel: &Panel, future: F) -> laravel::Result<()> {
    match (panel.tenancy(), current()) {
        (Some(tenancy), Some(tenant)) if tenancy.is_multi_database() => tenancy.run_for_tenant(&tenant, future).await?,
        _ => future.await,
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
    let Some(Record(tenant)) = tenancy
        .landlord_table(&tenancy.table)
        .filter(col(tenancy.slug.clone()).eq(slug.to_owned()))
        .first::<Record>()
        .await?
    else {
        return Ok(None);
    };
    let id = tenant.get("id").cloned().unwrap_or(Value::Null);
    let member = tenancy
        .landlord_table(&tenancy.pivot)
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
        mode: tenancy.mode,
        database_connection: None,
        landlord_connection: tenancy.resolved_landlord_connection(),
        ownership: tenancy.ownership.clone(),
        scoped: panel
            .resources()
            .iter()
            .filter(|resource| resource.scoped_to_tenant())
            .map(|resource| resource.model_table().to_owned())
            .collect(),
        shared: panel
            .resources()
            .iter()
            .filter(|resource| !resource.scoped_to_tenant())
            .map(|resource| resource.model_table().to_owned())
            .collect(),
    }))
}

fn ensure_tenant_connection(conn_name: &str, config: laravel::config::database::ConnectionConfig) {
    use laravel::config::database::Source;
    let needs_register = match laravel::db::manager().configuration(conn_name) {
        Ok(existing) => match (&existing.source, &config.source) {
            (Source::Url(a), Source::Url(b)) => a != b || existing.max_connections != config.max_connections,
            _ => false,
        },
        Err(_) => true,
    };
    if needs_register {
        laravel::db::manager().add_connection(conn_name, config);
    }
}

/// Makes the tenant in the URL the current one (and switches the active DB connection in
/// Multi-Database mode), or answers `404` when the user doesn't belong to it.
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
        let mut tenant = find(&self.panel, tenancy, &slug, &user).await?.or_abort(404)?;
        if tenancy.domain.is_some() {
            let host = request.host();
            let served = match tenancy.domain_of(&tenant.record) {
                // A tenant with its own domain lives only there.
                Some(domain) => domain.eq_ignore_ascii_case(&host),
                // Another tenant's domain serves that tenant only.
                None => !tenancy.domain_taken(&host, &Value::Null).await?,
            };
            served.then_some(()).or_abort(404)?;
        }
        laravel::context::add("tenant", &tenant.slug);

        let multi_conn = if tenancy.is_multi_database() {
            let resolver = tenancy
                .database_resolver
                .as_ref()
                .ok_or_else(|| laravel::Error::msg("multi_database tenancy requires a TenantDatabaseResolver"))?;
            let (conn_name, config) = resolver.0.resolve(&tenant)?;
            ensure_tenant_connection(&conn_name, config);
            tenant.database_connection = Some(conn_name.clone());
            Some(conn_name)
        } else {
            None
        };

        set(Some(&tenant));
        if tenancy.requires_subscription
            && let Some(Billing(billing)) = &tenancy.billing
            && !billing.is_subscribed(&tenant).await?
        {
            if request.expects_json() {
                return Err(laravel::abort(402));
            }
            return Ok(Response::new(Redirect::to(billing.billing_url(&tenant))));
        }

        if let Some(conn_name) = multi_conn {
            Ok(laravel::db::using_connection(conn_name, next.run(request)).await)
        } else {
            Ok(next.run(request).await)
        }
    }
}

/// `GET /{panel}`: the tenant whose domain the request is on, else the user's first tenant. A
/// user in no tenant registers one, when the panel lets them, or gets a `403`.
pub async fn choose(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    let tenancy = panel.tenancy().or_abort(404)?;
    let viewer = panel.viewer(&request).await?;
    let user = viewer.id().cloned().unwrap_or(Value::Null);
    let tenants = tenancy.tenants_of(&user).await?;
    let host = request.host();
    let on_domain = tenants.iter().find(|tenant| {
        tenancy
            .domain_of(tenant)
            .is_some_and(|domain| domain.eq_ignore_ascii_case(&host))
    });
    // Elsewhere, the first tenant that the domain doesn't keep from this one.
    let first = tenants.iter().find(|tenant| tenancy.domain_of(tenant).is_none());
    if let Some(tenant) = on_domain.or(first) {
        return Ok(Redirect::to(format!("{}/{}", panel.path(), tenancy.slug_of(tenant))));
    }
    // Only tenants on their own domains: the first, there.
    if let Some(tenant) = tenants.first() {
        let scheme = if request.is_secure() { "https:" } else { "http:" };
        return Ok(Redirect::to(format!("{scheme}{}", tenancy.url_of(&panel, tenant))));
    }
    if tenancy.registration {
        return Ok(Redirect::to(register_url(&panel)));
    }
    Err(laravel::abort(403))
}

fn register_url(panel: &Panel) -> String {
    format!("{}/{REGISTER}/register", panel.path())
}

fn profile_url(panel: &Panel, slug: &str) -> String {
    format!("{}/{slug}/{PROFILE}", panel.path())
}

// ---------------------------------------------------------------------------------------------
// Registration and profile

fn text(input: &Map<String, Value>, name: &str) -> String {
    input
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Checks a tenant's name and slug, and answers them: the slug, when left empty, is made from
/// the name.
async fn validate(
    panel: &Panel,
    tenancy: &Tenancy,
    locale: &str,
    input: &Map<String, Value>,
    except: &Value,
) -> laravel::Result<(String, String)> {
    let name = text(input, "name");
    let mut slug = text(input, "slug");
    if slug.is_empty() {
        slug = name.as_str().slug();
    }
    let mut errors = InvalidInput::new();
    if name.is_empty() {
        errors.add("name", panel.translate(locale, "The name is required.", &[]));
    } else if name.chars().count() > 255 {
        errors.add("name", panel.translate(locale, "The name is too long.", &[]));
    }
    let reserved = slug == REGISTER || crate::panel::is_unscoped(&slug);
    if slug.is_empty()
        || slug.len() > 100
        || reserved
        || !slug
            .chars()
            .all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || char == '-')
    {
        errors.add(
            "slug",
            panel.translate(locale, "Use lowercase letters, numbers, and dashes.", &[]),
        );
    } else {
        let mut taken = tenancy
            .landlord_table(&tenancy.table)
            .filter(col(tenancy.slug.clone()).eq(slug.clone()));
        if let Some(key) = record::key_value(except) {
            taken = taken.filter(col("id").ne(key));
        }
        if taken.exists().await? {
            errors.add("slug", panel.translate(locale, "This slug is already taken.", &[]));
        }
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }
    Ok((name, slug))
}

/// The columns of `table` that exist, among `created_at` and `updated_at`.
async fn timestamps(connection: &str, table: &str) -> laravel::Result<Vec<&'static str>> {
    let columns = laravel::db::connection(connection)?
        .schema()
        .columns(table.to_owned())
        .await?;
    Ok(["created_at", "updated_at"]
        .into_iter()
        .filter(|stamp| columns.iter().any(|column| column.name == *stamp))
        .collect())
}

/// `GET /{panel}/tenants/register`
pub async fn show_register(panel: CurrentPanel, request: Request) -> laravel::Result<Page> {
    let tenancy = panel.tenancy().filter(|tenancy| tenancy.registration).or_abort(404)?;
    let viewer = panel.viewer(&request).await?;
    let user = viewer.id().cloned().unwrap_or(Value::Null);
    let has_tenants = !tenancy.tenants_of(&user).await?.is_empty();
    Ok(inertia::render(
        "PolyPanel/RegisterTenant",
        props! {
            panel => panel.shell(Some(""), &viewer).await?,
            label => panel.translate(viewer.locale(), &tenancy.label, &[]),
            url => register_url(&panel),
            cancelUrl => has_tenants.then(|| panel.path().to_owned()),
        },
    ))
}

/// `POST /{panel}/tenants/register`: create a tenant, with the user as its first member.
pub async fn register(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    let tenancy = panel.tenancy().filter(|tenancy| tenancy.registration).or_abort(404)?;
    let viewer = panel.viewer(&request).await?;
    let user = viewer.id().cloned().or_abort(401)?;
    let user_key = record::key_value(&user).or_abort(401)?;
    let locale = panel.locale_for(&request);
    let input: Map<String, Value> = request.parse()?;
    let (name, slug) = validate(&panel, tenancy, &locale, &input, &Value::Null).await?;

    let mut values = Values::new()
        .set(tenancy.title.clone(), name)
        .set(tenancy.slug.clone(), slug.clone());
    let landlord = tenancy.resolved_landlord_connection();
    for stamp in timestamps(&landlord, &tenancy.table).await? {
        values = values.set(stamp, record::now());
    }
    let id: Value = tenancy
        .landlord_table(&tenancy.table)
        .insert_get_id(values, "id")
        .await?
        .into();
    tenancy
        .landlord_table(&tenancy.pivot)
        .insert(
            Values::new()
                .set(tenancy.pivot_tenant.clone(), record::key_value(&id).or_abort(500)?)
                .set(tenancy.pivot_user.clone(), user_key),
        )
        .await?;
    Ok(Redirect::to(format!("{}/{slug}", panel.path())))
}

/// `GET /{panel}/{tenant}/tenant-profile`
pub async fn show_profile(panel: CurrentPanel, request: Request) -> laravel::Result<Page> {
    let tenancy = panel.tenancy().filter(|tenancy| tenancy.profile).or_abort(404)?;
    let tenant = current().or_abort(404)?;
    let viewer = panel.viewer(&request).await?;
    Ok(inertia::render(
        "PolyPanel/EditTenantProfile",
        props! {
            panel => panel.shell(Some(""), &viewer).await?,
            label => panel.translate(viewer.locale(), &tenancy.label, &[]),
            tenant => json!({ "name": tenant.name, "slug": tenant.slug }),
            url => profile_url(&panel, &tenant.slug),
        },
    ))
}

/// `PUT /{panel}/{tenant}/tenant-profile`: rename the current tenant, or change its slug.
pub async fn update_profile(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    let tenancy = panel.tenancy().filter(|tenancy| tenancy.profile).or_abort(404)?;
    let tenant = current().or_abort(404)?;
    let locale = panel.locale_for(&request);
    let input: Map<String, Value> = request.parse()?;
    let (name, slug) = validate(&panel, tenancy, &locale, &input, &tenant.id).await?;
    let mut values = Values::new()
        .set(tenancy.title.clone(), name)
        .set(tenancy.slug.clone(), slug.clone());
    let landlord = tenancy.resolved_landlord_connection();
    if timestamps(&landlord, &tenancy.table).await?.contains(&"updated_at") {
        values = values.set("updated_at", record::now());
    }
    tenancy
        .landlord_table(&tenancy.table)
        .filter(col("id").eq(record::key_value(&tenant.id).or_abort(404)?))
        .update(values)
        .await?;
    inertia::flash(
        "polypanel",
        json!({ "type": "success", "message": panel.translate(&locale, "Saved.", &[]) }),
    )?;
    Ok(Redirect::to(profile_url(&panel, &slug)))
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
            json!({
                "name": tenancy.title_of(tenant),
                "url": tenancy.url_of(panel, tenant),
                "current": tenancy.slug_of(tenant) == current.slug,
            })
        })
        .collect();
    Ok(json!({
        "label": panel.translate(viewer.locale(), &tenancy.label, &[]),
        "name": current.name,
        "url": format!("{}/{}", panel.path(), current.slug),
        "mode": tenancy.mode().as_str(),
        "tenants": tenants,
        "registerUrl": tenancy.registration.then(|| register_url(panel)),
        "profileUrl": tenancy.profile.then(|| profile_url(panel, &current.slug)),
        "billingUrl": tenancy.billing.as_ref().map(|Billing(billing)| billing.billing_url(&current)),
    }))
}
