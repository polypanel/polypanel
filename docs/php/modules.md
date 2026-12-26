# Schema engine and dynamic modules in PHP

PolyPanel can store the description of a form and a table as JSON, called a schema. It uses schemas in
two ways:

- **Compiled schemas**: your PHP resources, saved ahead of time.
- **Dynamic modules**: whole sections of the panel that exist only as JSON, with no class, model, or table
  of their own. You write them as files, or users build them in the panel.

You don't need any of this for normal [resources](resources.md).

## Setup

```shell
php artisan vendor:publish --tag=polypanel-config
php artisan polypanel:schemas-table
php artisan polypanel:dynamic-tables
php artisan migrate
```

In `.env`, store the schemas in the database:

```shell
POLYPANEL_SCHEMA_DRIVER=database
```

> **Warning:** the default driver is `cache`, where `php artisan cache:clear` deletes every schema,
> modules built by users included. Use it only for compiled schemas, which you can compile again.

## Your first module

Turn modules on for the panel:

```php
Panel::make('admin')->dynamicModules()
```

Then describe one in `schemas/supplier-evaluations.json`, at the root of the application:

```json
{
    "schema_key": "admin.supplier-evaluations",
    "panel": "admin",
    "resource": {
        "slug": "supplier-evaluations",
        "label": "Supplier Evaluation",
        "pluralLabel": "Supplier Evaluations",
        "navigationIcon": "clipboard-document-list",
        "navigationGroup": "Operations",
        "recordTitleAttribute": "supplier_name",
        "softDeletes": true
    },
    "form": {
        "columns": 2,
        "fields": [
            { "name": "supplier_name", "kind": "text", "label": "Supplier", "required": true },
            { "name": "score", "kind": "number", "label": "Score", "required": true, "min": 0, "max": 100 },
            {
                "name": "status",
                "kind": "select",
                "label": "Status",
                "required": true,
                "default": "pending",
                "options": [
                    { "value": "pending", "label": "Pending" },
                    { "value": "approved", "label": "Approved" }
                ]
            }
        ]
    },
    "table": {
        "searchable": true,
        "columns": [
            {
                "name": "supplier_name",
                "label": "Supplier",
                "searchable": true,
                "sortable": true,
                "format": { "type": "text" }
            },
            { "name": "score", "label": "Score", "sortable": true, "format": { "type": "number", "decimals": 0 } }
        ]
    }
}
```

```shell
php artisan polypanel:compile
```

The module appears in the sidebar at `/admin/supplier-evaluations`, with a list, search, create, edit, and
view pages, and soft deletes. Without `panel`, it appears in every panel that has modules on. When a
resource has the same slug, the resource wins.

The [JSON protocol](../protocol.md) lists every field kind, column format, and option. The folder is
`engine.json_path` in `config/polypanel.php`.

### Where the records are

All modules share two tables: `dynamic_records`, with each record's values as JSON, and
`dynamic_record_indexes`, a copy of the values used to search, sort, and filter. Columns that are
searchable, sortable, or used by a filter are indexed for you, along with fields marked
`"indexed": true`. After you change which ones are, rebuild the index:

```shell
php artisan polypanel:reindex admin.supplier-evaluations
```

### Who can use a module

> **Important:** everyone who can open the panel can create, edit, and delete a module's records. There
> are no `canEdit`-style rules for modules. Put sensitive ones in a panel with its own
> [`canAccess()`](panels.md#who-can-open-the-panel).

Single fields can be limited to [roles](panels.md#roles), and the server enforces it as for
[a resource's form](forms.md#field-permissions):

```json
{
    "name": "salary",
    "kind": "number",
    "label": "Salary",
    "permissions": { "view": ["admin", "hr"], "edit": ["admin"] }
}
```

Set `permissions` on each field. On a section, they only hide it from the page.

A workflow button isn't limited by the permissions of the field it changes.

## The visual builder

```php
Panel::make('studio')
    ->path('/studio')
    ->login()
    ->canAccess(fn ($user): bool => (bool) $user?->is_admin)
    ->builder()
```

`builder()` adds a **Module Builder** page at `/studio/builder`, and turns modules on. There, users add
fields and columns, try the form with sample values, save drafts, publish, and go back to an earlier
version. A draft isn't in the sidebar until it is published.

Everyone who can open the panel can use its builder, which is why this example keeps it in a panel for
admins.

## Computed fields

A field with `computed` gets its value from others, by a small expression. The server calculates it, and
ignores a value sent for it when the field is `readOnly`:

```json
{
    "name": "total",
    "kind": "number",
    "label": "Total",
    "readOnly": true,
    "computed": {
        "op": "round",
        "precision": 2,
        "args": [
            {
                "op": "mul",
                "args": [
                    { "op": "field", "name": "quantity" },
                    { "op": "field", "name": "unit_price" }
                ]
            }
        ]
    }
}
```

| Kind | Operations |
| --- | --- |
| Values | `literal` (with `value`), `field` (with `name`) |
| Numbers | `add`, `sub`, `mul`, `div`, `round` (with `precision`), `min`, `max` |
| Text | `concat` (with `separator`) |
| Comparisons | `eq`, `neq`, `gt`, `gte`, `lt`, `lte` |
| Logic | `and`, `or`, `not`, `coalesce`, `if` (with `cond`, `then`, `else`) |

Dividing by zero gives `0`. Expressions are data, never code: nothing in a schema is executed.

## Workflows

`workflows` moves a field through states, with a button for each move:

```json
{
    "workflows": {
        "field": "status",
        "initial": "draft",
        "transitions": [
            { "name": "approve", "label": "Approve", "from": ["draft"], "to": "approved", "color": "success" },
            { "name": "reopen", "label": "Reopen", "from": ["*"], "to": "draft", "requiresConfirmation": true }
        ]
    }
}
```

A button shows when the record is in one of the `from` states (`*` is any), and the server refuses a move
from another. The field can still be changed in the form; make it `readOnly` there to allow only the
buttons.

## Relationships

A select can offer the records of another module, or the rows of a table:

```json
[
    {
        "name": "supplier_id",
        "kind": "select",
        "label": "Supplier",
        "relation": { "target": "dynamic", "schema_key": "admin.suppliers", "title_field": "name" }
    },
    {
        "name": "customer_id",
        "kind": "select",
        "label": "Customer",
        "relation": { "target": "table", "table": "customers", "value_column": "id", "title_column": "name" }
    }
]
```

It offers up to 200 options. The server doesn't check that the value sent is one of them.

> **Warning:** whoever uses the builder can point a relationship at any table of the database, and read
> two of its columns.

## Changing a module

Each change saves a new version, and records remember the version they were saved with. When you rename a
field or add one, `upcast` tells PolyPanel how to read older records:

```json
{
    "upcast": [
        {
            "from_version": 1,
            "rename": { "amount": "unit_price" },
            "defaults": { "quantity": 1 }
        }
    ]
}
```

The rule applies to records saved with version 1 or older, each time they are read. `copy` works like
`rename`, and keeps the old value.

## Revisions

Every create, edit, delete, restore, and workflow move of a module's record is written to
`dynamic_record_revisions`: who did it, the values before and after, and the fields that changed. There is
no page for it yet, but the panel answers with JSON:

| Request | Answer |
| --- | --- |
| `GET /admin/{module}/{id}/revisions` | the record's history, newest first |
| `POST /admin/{module}/{id}/revisions/{revision}/restore` | puts the record back as it was |

Both respect the fields' permissions: fields the user can't see are left out, and fields they can't edit
keep their current value.

## Adding a module from code

```php
use PolyPanel\Engine\SchemaEngine;

app(SchemaEngine::class)->registerSchema(
    'admin.suppliers',
    $schema,
    source: 'ai',
    status: 'draft',
);
```

Every schema is checked before it is saved, wherever it comes from: field kinds, duplicate names,
expressions, and text that looks like a script. A bad one throws a `SchemaLintException` whose `errors`
lists the problems.

`polypanel:compile` doesn't overwrite a schema that came from the builder or from an `ai` source, unless
you add `--force`.

## Compiled schemas

By default, a resource's form and table are built from your PHP code on each request. To read them from
the stored schemas instead:

```php
Panel::make('admin')->useCompiledSchemas()
```

Then run `php artisan polypanel:compile` on every deploy. A resource that wasn't compiled is still built
from code.

The stored form is as it was when you compiled it. Options that `Select::relationship()` loads with the
page are stored too, so new related records don't show until you compile again. Use `remote()` for those.

In a single-database [tenant panel](tenancy.md), resources are always built from code, because the stored
options would be the rows of every tenant.

## Turning a module into code

When a module outgrows JSON, `polypanel:eject` writes a migration, an Eloquent model, and a resource for
it:

```shell
php artisan polypanel:eject admin.supplier-evaluations --name=SupplierEvaluation --table=supplier_evaluations
php artisan migrate
php artisan polypanel:eject admin.supplier-evaluations --name=SupplierEvaluation --table=supplier_evaluations --migrate-data
```

The second run copies the records, and keeps the originals. It writes a second migration for the same
table, which you should delete.

> **Warning:** the generated resource doesn't run as it is. In
> `app/PolyPanel/Resources/SupplierEvaluationResource.php`, replace the `$model` property with a
> [`model()`](resources.md) method, remove `->searchable()` after `$table`, and change `BooleanColumn` to
> `IconColumn::make(...)->boolean()`. Then add select options, workflows, and computed fields yourself,
> and register the resource in the panel.
