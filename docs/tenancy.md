# Multi-tenancy

A tenant panel splits its records between tenants, such as teams, stores, or companies. Each user
belongs to one or more tenants and works in one at a time: the tenant's slug is in every URL of
the panel, as `/workspace/cairo/tasks`, and the panel only shows and changes that tenant's rows.

```rust
use polypanel::prelude::*;

pub fn panel() -> Panel {
    Panel::make()
        .id("workspace")
        .path("/workspace")
        .login::<User>()
        .tenant(Tenancy::make("teams").label("Team"))
        .resource(TaskResource)
        .widgets([Stat::count("Tasks", "tasks")])
        .build()
}
```

## One database or many

| | Single database | Multi-database |
| --- | --- | --- |
| Tenants' rows | together, told apart by an ownership column such as `team_id` | each tenant has its own database |
| Turn on with | the default, or `.single_database()` | `.multi_database_url_column("database")` or `.multi_database(..)` |
| Migrations | run once | run in every tenant's database |
| Fits | most apps, many small tenants | tenants that need separate storage, backups, or servers |

URLs, the tenant menu, and permissions work the same in both. The next sections describe a single
database; [multi-database tenancy](#multi-database-tenancy) lists what changes.

## Tables

`Tenancy::make("teams")` expects:

| Table | Columns | Change with |
| --- | --- | --- |
| `teams` | `id`, `slug` (in URLs), `name` (shown in the menu) | `.slug_attribute("..")`, `.title_attribute("..")` |
| `team_user` | `user_id`, `team_id`: who belongs to which team | `.members("memberships", "member_id", "team_id")` |
| each resource table | `team_id`: the tenant the row belongs to | `.ownership("store_id")` |

```rust
tx.schema().create("teams", |table| {
    table.id();
    table.string("name");
    table.string("slug").unique();
    table.timestamps();
}).await?;
tx.schema().create("team_user", |table| {
    table.big_integer("team_id").index();
    table.big_integer("user_id").index();
}).await?;
tx.schema().create("tasks", |table| {
    table.id();
    table.big_integer("team_id").index();
    table.string("title");
    table.timestamps();
}).await?;
```

## What is scoped

Every resource table of the panel belongs to the tenant:

- lists, searches, filters, global search, and record pages only see the tenant's rows, so a
  record of another tenant answers `404`, as do updates, deletes, and actions on it;
- new rows, rows created from a select's create option form, imported rows, and copies get the
  tenant's key, whatever the input says;
- dashboard widgets, exports (queued ones too), relationship options, and relation managers count
  and list the tenant's rows only.

A resource whose table is shared by every tenant, such as a list of countries, opts out:

```rust
impl Resource for CountryResource {
    fn scoped_to_tenant(&self) -> bool {
        false
    }
}
```

A field's `.unique()` rule checks the whole table, so two tenants can't use the same value. To allow
that, check it in your own validation instead.

## Dynamic modules and schemas

[Dynamic modules](engine.md) and the visual builder are split between tenants too, through the
`tenant_id` column of `polypanel_schemas`, `dynamic_records`, and `dynamic_record_revisions`:

- a tenant only sees its own records, revisions, and the modules it built;
- modules compiled from code with `polypanel:compile` are shared: every tenant reads them until it
  saves its own version in the builder, which other tenants don't see. A tenant can't delete a
  shared module;
- a relation to a database table only offers the tenant's rows when the table has the ownership
  column. A table without it is shared by every tenant.

## Multi-database tenancy

Each tenant's resources, dynamic records, and schemas live in its own database. A central database,
the landlord, keeps the users, the tenants table, and the pivot table.

Give the tenants table a column with each tenant's database URL (SQLite, PostgreSQL, or MySQL):

```rust
Tenancy::make("teams")
    .label("Team")
    .multi_database_url_column("database")
```

To build the connection yourself, for example to keep passwords out of the tenants table, write a
resolver. It returns the connection's name, which must be different for each tenant, and its
configuration:

```rust
use laravel::config::database::ConnectionConfig;
use polypanel::prelude::*;

struct TeamDatabases;

impl TenantDatabaseResolver for TeamDatabases {
    fn resolve(&self, tenant: &Tenant) -> laravel::Result<(String, ConnectionConfig)> {
        let base = std::env::var("TENANT_DATABASE_SERVER")?;
        let url = format!("{base}/team_{}", tenant.id);
        Ok((format!("team_{}", tenant.id), ConnectionConfig::new(url)))
    }
}

Tenancy::make("teams").multi_database(TeamDatabases)
```

On each request the panel checks on the landlord that the user belongs to the tenant, then runs the
request on the tenant's connection. The landlord is the app's default connection, unless you name
another with `.landlord_connection("central")`.

What to know before you choose it:

- PolyPanel doesn't create the databases. Create and migrate each one before its tenant opens the
  panel. [Registration](#registering-tenants) only adds the tenant's row on the landlord.
- Resource tables don't need the ownership column. A resource that isn't `scoped_to_tenant` is still
  read from the tenant's database.
- With `DatabaseDriver`, modules compiled from code aren't shared between databases: run
  `polypanel:compile` against each one.
- The `imports`, `failed_import_rows`, `exports`, and `notifications` tables belong in each tenant's
  database. Queued imports and exports wait in the landlord's `jobs` table, and a worker runs each
  one on its tenant's database.
- With the `database` queue, set `DB_QUEUE_CONNECTION` to the landlord's connection, so jobs you
  dispatch from a tenant's request wait there too.

## URLs and the tenant menu

- `/workspace` sends a user to their first tenant, by name. A user in no tenant goes to
  [register one](#registering-tenants), or gets a `403` when the panel doesn't allow that.
- `/workspace/{tenant}/...` answers `404` when the user doesn't belong to the tenant, or it
  doesn't exist.
- The login, logout, profile, registration, password reset, and language pages have no tenant in
  their URL.
- The sidebar shows the current tenant above the navigation, with a menu to switch to another.

The menu also links to the tenant's [profile](#the-tenants-profile), its
[billing](#billing), and [registration](#registering-tenants), when the panel has them.

`panel.url(&["tasks"])` adds the current tenant, so links, redirects, and the notifications of
queued imports and exports stay under it.

## Registering tenants

`.registration()` lets users create tenants at `/workspace/tenants/register`: they give a name
and a slug (left empty, it is made from the name), and become the new tenant's first member,
through a row in the pivot table. The slug must be lowercase letters, numbers, and dashes, unused
by another tenant, and not one of the panel's own pages, such as `profile` or `tenants`. When the
tenant table has `created_at` and `updated_at`, they are filled in.

```rust
Tenancy::make("teams")
    .label("Team")
    .registration()
```

## The tenant's profile

`.profile()` lets the members of a tenant rename it and change its slug at
`/workspace/{tenant}/tenant-profile`. After a new slug, the panel moves to the tenant's new URLs.
Who may do this is up to the panel's `can_access` and the tenancy: every member can.

## Tenants on their own domains

`.domain_attribute("domain")` reads each tenant's own domain from that column, such as
`cairo.example.com`:

- a tenant with a domain is only served there: under any other host its pages answer `404`;
- a tenant's domain serves that tenant only, so another tenant's pages answer `404` on it;
- `/workspace` on a tenant's domain opens that tenant, and the tenant menu links to tenants on
  their domains with full page loads.

Tenants without a domain are served on the application's own hosts. Make sure the domains are in
`TrustHosts` (or your proxy) so requests for them reach the application.

## Billing

`.billing(..)` takes your [`TenantBilling`](https://docs.rs/polypanel/latest/polypanel/tenancy/trait.TenantBilling.html):
whether a tenant is subscribed, and where it manages its subscription. The tenant menu links to
its billing page. With `.requires_subscription()`, a tenant without a subscription is sent there
before it uses the panel (JSON requests get a `402`).

```rust
struct Billing;

impl TenantBilling for Billing {
    fn is_subscribed<'a>(&'a self, tenant: &'a Tenant) -> SubscribedFuture<'a> {
        Box::pin(async move { Ok(tenant.record["plan"] != "expired") })
    }

    fn billing_url(&self, tenant: &Tenant) -> String {
        format!("https://billing.example.com/teams/{}", tenant.slug)
    }
}

Tenancy::make("teams")
    .billing(Billing)
    .requires_subscription()
```

## In your own code

`polypanel::tenancy::current()` is the request's tenant: its key, slug, name, and row. It is kept in
the request's hidden context, so a job queued from the request runs for the same tenant. Outside
a request, such as in a console command or a test, make one current with
`polypanel::tenancy::set(Some(&tenant))`.

In your own jobs, carry the `Tenant` with the job and run its work with `run_for_tenant`. It makes the
tenant current, switches to its database in multi-database mode, and puts the previous tenant back
at the end:

```rust
let tasks = tenancy
    .run_for_tenant(&tenant, async { laravel::db::table("tasks").count().await })
    .await??;
```

Queries you write yourself aren't filtered for you: in a single database, add the ownership column to
them.

In policies, `viewer.tenant()` is the same tenant:

```rust
fn can_delete(&self, viewer: &Viewer, _record: &Map<String, Value>) -> bool {
    // Only the team's owner deletes its tasks.
    viewer
        .tenant()
        .is_some_and(|team| Some(&team.record["owner_id"]) == viewer.id())
}
```

`Tenancy::tenants_of(&user_id)` lists the tenants a user belongs to.

The demo's workspace panel (`demo/src/workspace`) has two teams. Log in as `test@example.com`,
who is in both, or `dubai@example.com`, who is in Dubai only. Its tenancy has registration, the
profile page, a `domain` column, and billing that sends teams whose `plan` is `expired` to a
billing site.
