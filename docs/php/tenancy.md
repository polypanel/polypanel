# Multi-tenancy in PHP

A tenant panel splits its records between tenants, such as teams, stores, or companies. Each user
belongs to one or more tenants and works in one at a time: the tenant's slug is in every URL, as
`/workspace/cairo/tasks`, and the resources only show and change that tenant's records.

```php
use PolyPanel\Tenancy\Tenancy;

Panel::make('workspace')
    ->path('/workspace')
    ->login()
    ->tenant(Tenancy::make('teams')->label('Team'))
    ->resources([TaskResource::class])
```

A tenant panel needs signed-in users, so give it `login()` or `authenticated()`.

## One database or many

| | Single database | Multi-database |
| --- | --- | --- |
| Tenants' rows | together, told apart by a column such as `team_id` | each tenant has its own database |
| Turn on with | the default, or `singleDatabase()` | `multiDatabase()` |
| Migrations | run once | run in every tenant's database |
| Fits | most apps, many small tenants | tenants that need separate storage or backups |

## Tables

`Tenancy::make('teams')` expects:

| Table | Columns | Change with |
| --- | --- | --- |
| `teams` | `id`, `slug` (in URLs), `name` (in the menu) | `slugAttribute()`, `titleAttribute()` |
| `team_user` | `user_id`, `team_id`: who belongs to which team | `members('memberships', 'member_id', 'team_id')` |
| each resource's table | `team_id`: the tenant the row belongs to | `ownership('store_id')` |

```php
Schema::create('teams', function (Blueprint $table): void {
    $table->id();
    $table->string('name');
    $table->string('slug')->unique();
    $table->timestamps();
});

Schema::create('team_user', function (Blueprint $table): void {
    $table->foreignId('team_id')->constrained()->cascadeOnDelete();
    $table->foreignId('user_id')->constrained()->cascadeOnDelete();
});

Schema::create('tasks', function (Blueprint $table): void {
    $table->id();
    $table->foreignId('team_id')->constrained();
    $table->string('title');
    $table->timestamps();
});
```

You create the teams and their members yourself: the PHP package has no page for it yet.

## What is kept apart

In a single database:

- lists, search, global search, exports, and record pages only see the tenant's rows; a record of another
  tenant answers `404`, and so do edits, deletes, and actions on it;
- new rows get the tenant's key, whatever the request says, and so do records made with a select's
  `createOptionForm()`;
- selects and relation managers only offer and accept the tenant's rows, when the related table has the
  ownership column.

A table that every tenant shares, such as a list of countries, opts out:

```php
class CountryResource extends Resource
{
    public function scopedToTenant(): bool
    {
        return false;
    }
}
```

A resource that overrides `query()` must start from `parent::query()`, or it loses this protection.

### What isn't

These read the whole table in a single database, so scope them yourself:

- **Widgets.** See [below](#dashboard-widgets).
- **The options of `SelectFilter::relationship()`.** The filter lists the related rows of every tenant,
  although the records it finds are the tenant's own. For a table with an ownership column, use
  `options()` with your own query.
- **`unique()`.** Two tenants can't use the same value. To allow it, use a rule of your own:

```php
use Illuminate\Validation\Rule;
use PolyPanel\Tenancy\TenantContext;

TextInput::make('code')->rules([
    Rule::unique('tasks', 'code')
        ->where('team_id', app(TenantContext::class)->id())
        ->ignore(request()->route('recordId')),
])
```

- **Queries you write**, in actions, hooks, and your own code.

### Dashboard widgets

`Stat::count`, `sum`, and `avg`, charts on a table, and `TableWidget` count the rows of every tenant.
Use a closure with the tenant's key instead:

```php
Stat::make('Tasks', fn (): int => Task::where('team_id', app(TenantContext::class)->id())->count()),

Chart::bar('Tasks by status')->using(function (): array {
    $counts = Task::where('team_id', app(TenantContext::class)->id())
        ->selectRaw('status, count(*) as total')
        ->groupBy('status')
        ->pluck('total', 'status');

    return ['labels' => $counts->keys()->all(), 'data' => $counts->values()->all()];
}),
```

In multi-database mode they read the tenant's own database, so there is nothing to do.

## Multi-database tenancy

Each tenant's resources, dynamic records, and schemas live in its own database. A central one, the
landlord, keeps the users, the tenants, and who belongs to which.

```php
Tenancy::make('teams')->multiDatabase()
```

This reads the name of the tenant's database from the `database` column of `teams` (a file path for
SQLite), and takes the rest of the connection from the landlord. For another column, use
`multiDatabase(databaseColumn: 'db_name')`. To build the whole connection yourself, give it a closure:

```php
Tenancy::make('teams')->multiDatabase(fn (object $team): array => [
    ...config('database.connections.mysql'),
    'host' => $team->db_host,
    'database' => "team_{$team->id}",
])
```

On each request, the panel checks on the landlord that the user belongs to the tenant, then makes the
tenant's connection the default one until the response is ready. Models with a `$connection` of their own
stay on it.

What to know before you choose it:

- The landlord is the default connection, unless you name another with `landlordConnection('central')`.
- Resource tables don't need the ownership column.
- The user model is read before the switch. If you query it from the panel's pages, give it
  `protected $connection` with the landlord's name.
- With the `database` cache, session, or queue driver, set its connection to the landlord's in the
  config. Otherwise it looks for its tables in the tenant's database.

### Creating a tenant's database

`provisionDatabase()` runs your code on a tenant's connection, and puts the previous one back. It creates
the file for SQLite; for other servers, create the database first.

```php
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\DB;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Tenancy\TenantDatabaseManager;

$tenancy = PolyPanel::get('workspace')->getTenancy();
$team = DB::table('teams')->where('slug', 'cairo')->first();

app(TenantDatabaseManager::class)->provisionDatabase($tenancy, $team, function (string $connection): void {
    Artisan::call('migrate', [
        '--database' => $connection,
        '--path' => 'database/migrations/tenant',
        '--force' => true,
    ]);
});
```

Keep the tenants' migrations in a folder of their own, as here, and run this for every tenant when you
add one.

## URLs and the tenant menu

- `/workspace` sends a user to their first tenant, by name. A user in no tenant gets a `403`.
- `/workspace/{tenant}/...` answers `404` when the user doesn't belong to the tenant, or it doesn't
  exist.
- The login, logout, profile, and language pages have no tenant in their URL.
- The sidebar shows the current tenant, with a menu to switch to another.

## In your own code

`app(TenantContext::class)` is the request's tenant:

```php
$tenant = app(TenantContext::class);

$tenant->active();       // false outside a tenant panel
$tenant->id();
$tenant->slug();
$tenant->record()->plan; // any column of the tenants table
```

A queued job or a command has no tenant. Carry its id, and run the work with `runForTenant()`, which also
switches the database in multi-database mode:

```php
public function handle(TenantDatabaseManager $databases): void
{
    $tenancy = PolyPanel::get('workspace')->getTenancy();
    $team = DB::connection($tenancy->getLandlordConnection())->table('teams')->find($this->teamId);

    $databases->runForTenant($tenancy, $team, function (): void {
        // The tenant is current here.
    });
}
```

## Dynamic modules

[Dynamic modules](modules.md) and the visual builder are split between tenants too. A tenant sees its own
records and revisions, and the modules it built. In a single database, modules compiled from code are
shared: every tenant reads them until it saves its own version, which the others don't see. In
multi-database mode, compile them in each tenant's database, inside `runForTenant()`.
