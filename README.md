# PolyPanel

The modern, polyglot alternative to [FilamentPHP](https://filamentphp.com) for **Laravel (PHP)** and
**[Laravel for Rust](https://github.com/laravel/rust)** (with **Go** on the roadmap).

PolyPanel keeps Filament's expressive, fluent server-side developer experience (`Form`, `Table`,
`Infolist`, `Action`, `RelationManager`, `Widgets`) and replaces Livewire + Blade with a single
**Inertia.js + React 19 + Tailwind** renderer driven by one declarative JSON protocol — adding
**Hybrid Dynamic Modules (`SchemaEngine`)** and **first-class Arabic & RTL** out of the box.

![List page](docs/screenshots/list.png)

> **Status:** `0.1`. Read [`DNA.md`](DNA.md) for the project constitution and [`docs/PLAN.md`](docs/PLAN.md)
> for the master roadmap (Compile Engine, Dynamic Data Engine, Visual Module Builder, and AI Co-Pilot).
> Panels, resources, forms with reactive fields, tables, view pages, actions, authorization, soft
> deletes, dashboard widgets, global search, custom pages, generators, dark mode, and Arabic with
> right-to-left layouts all work and are tested.

| | |
| --- | --- |
| ![Dashboard](docs/screenshots/dashboard.png) | ![View page](docs/screenshots/view.png) |
| ![Dark mode](docs/screenshots/dark.png) | ![Arabic](docs/screenshots/rtl.png) |

## Documentation

Read the [guides](docs/README.md): [getting started](docs/getting-started.md),
[Laravel PHP guides](docs/php/README.md), [canonical JSON protocol](docs/protocol.md),
[SchemaEngine](docs/engine.md), [panels](docs/panels.md), [resources](docs/resources.md),
[forms](docs/forms.md), [tables](docs/tables.md), [view pages](docs/infolists.md),
[actions](docs/actions.md), [notifications](docs/notifications.md), [dashboard](docs/dashboard.md),
[custom pages](docs/custom-pages.md), and [the React package](docs/frontend.md).

## Why PolyPanel instead of FilamentPHP?

Filament is built on Livewire and Blade, tying your admin UI to PHP-only server round-trips and
making RTL inconsistent across plugins. PolyPanel brings Filament's fluent server-side API to a
modern **Inertia + React** (and planned Vue) frontend shared across **Laravel PHP**, **Laravel Rust**,
and future **Go**, plus a hybrid **SchemaEngine** for zero-migration dynamic modules.

| | FilamentPHP | PolyPanel |
| --- | --- | --- |
| Rendering | Livewire + Blade + Alpine.js | **Inertia.js + React 19 + Tailwind** (`@polypanel/vue` planned) |
| Backends | PHP only | **Laravel PHP (`polypanel/laravel`)**, **Laravel Rust (`polypanel`)**, future **Go** |
| Resource authoring | Code-First only | **Hybrid:** Code-First `Resource`s + **Dynamic Modules** (`SchemaEngine`) + `Eject to Code` |
| Arabic & RTL | Patchwork across themes/plugins | **RTL-Native:** logical CSS (`start`/`end`) and mirrored charts built in |
| Validation & DB | Laravel rules + Eloquent | Eloquent + Laravel rules (PHP) / `laravel::db` + derived rules (Rust) |

## Example

```rust
use polypanel::prelude::*;

pub struct ProductResource;

impl Resource for ProductResource {
    fn model_table(&self) -> &str {
        "products"
    }

    fn navigation_icon(&self) -> &str {
        "shopping-bag"
    }

    fn form(&self, form: Form) -> Form {
        form.columns(2).schema([
            TextInput::make("name").required().max_length(255),
            TextInput::make("sku").label("SKU").required().unique(),
            Textarea::make("description").column_span_full(),
            TextInput::make("price").numeric().required().min_value(0.0).prefix("$"),
            Select::make("status").options([("draft", "Draft"), ("published", "Published")]).required(),
            Toggle::make("is_featured").label("Featured"),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("name").searchable().sortable().description("sku"),
                TextColumn::make("price").money("USD").sortable(),
                TextColumn::make("status").colors([("draft", "gray"), ("published", "success")]),
                IconColumn::make("is_featured").boolean(),
            ])
            .filters([
                SelectFilter::make("status").options([("draft", "Draft"), ("published", "Published")]),
                TernaryFilter::make("is_featured"),
            ])
            .default_sort("name", false)
    }
}
```

Register a panel in `src/app.rs`:

```rust
use polypanel::prelude::*;

Application::configure().with_providers(|providers| {
    providers.add(PolyPanelServiceProvider::new(
        Panel::make()
            .path("/admin")
            .brand_name("Acme")
            .primary_color("amber")
            .authenticated()
            .resource(ProductResource)
            .widgets([Stat::count("Products", "products").icon("shopping-bag")])
            .build(),
    ));
})
```

## Installation

1. Add the crate (the database driver comes from your application's `laravel-rust` features):

    ```toml
    [dependencies]
    polypanel = { git = "https://github.com/polypanel/polypanel" }
    ```

2. Add the React package to your frontend with `npm install github:polypanel/react` (a read-only
   copy of `packages/polypanel-react`), and let Tailwind scan it in `resources/css/app.css`:

    ```css
    @source '../../node_modules/@polypanel/react/src';
    ```

3. Serve a panel from a service provider. `PolyPanelServiceProvider` also adds PolyPanel's console commands:

    ```rust
    providers.add(PolyPanelServiceProvider::new(Panel::make().build()));
    ```

4. Run `polypanel:install`. It writes the one-line page files Inertia (and Vite) need to find the
   panel's pages, the way you would publish a package's views in Laravel, and a panel in
   `src/admin/mod.rs`:

    ```shell
    cargo run -- polypanel:install
    ```

    ```tsx
    // resources/js/pages/PolyPanel/ListRecords.tsx (and Dashboard, CreateRecord, EditRecord, ViewRecord,
    // Login, Register, RequestPasswordReset, ResetPassword, EmailVerificationPrompt, EditProfile)
    export { default } from '@polypanel/react/pages/ListRecords';
    ```

    Then add `pub mod admin;` to `src/lib.rs` and serve `crate::admin::panel()` instead.

## Generators

```shell
cargo run -- make:polypanel-resource Product              # src/admin/products.rs, for the products table
cargo run -- make:polypanel-resource Product --generate   # build the form and table from the columns
cargo run -- make:polypanel-resource Person --table people
cargo run -- make:polypanel-page SalesOverview            # a custom page and its React component
cargo run -- make:polypanel-plugin Blog                   # a plugin's Rust and React halves
cargo run -- polypanel:notifications-table               # the migration for database notifications
cargo run -- polypanel:imports-table                     # the migration for CSV imports
cargo run -- polypanel:exports-table                     # the migration for queued exports
cargo run -- polypanel:mfa-table                         # the users table's columns for multi-factor authentication
```

Each command registers what it writes in `src/admin/mod.rs`: the `mod` line and a `.resource(..)`
or `.page(..)` call on the panel. `--generate` reads the table from the database, so run its
migration first. It picks a field and a column from each column's type: toggles for booleans,
numeric inputs, date pickers, text areas for long text, and a relationship select and
`category.name` column for a `category_id` foreign key. Generators never overwrite a file unless
you pass `--force`. Without the service provider, add the commands with
`.with_commands(|commands, _| polypanel::commands::register(commands))`.

## Features

- **Panel**: path, brand name, logo (with a dark mode logo) and favicon, primary color, sidebar
  navigation with groups and badges, a sidebar that folds to icons or navigation in the top bar,
  user menu items, optional authentication, database transactions around saves and their hooks,
  unsaved changes alerts, and email changes confirmed from the new address.
- **Resources**: list, create, edit, delete and bulk delete, with labels and slugs derived from the
  table name.
- **Forms**: `TextInput` (text, email, password, numeric), `Textarea`, `Select`, `Toggle`,
  `Checkbox`, `Radio`, `CheckboxList`, `TagsInput`, `KeyValue`, `ColorPicker`, `MarkdownEditor`,
  `RichEditor`, `Repeater`, `Builder`, `DatePicker`, `DateTimePicker`, `TimePicker`, `Slider`,
  `ToggleButtons`, `CodeEditor`, `OneTimeCodeInput`, `MorphToSelect` (a type and a row, in two
  columns), `TableSelect` (rows picked from a modal table), `Hidden`, and `Placeholder`, laid out with `Section`, `Grid`, `Fieldset`, `Tabs`, and `Wizard` steps, each
  checked on the server before the next. Required fields, length, value and item limits, select
  options, and `unique()` (ignoring the record being edited) become validation rules automatically,
  including the fields inside each repeater item and builder block. Lists and objects are stored as
  JSON text, and rich text is cleaned on the server to formatting only. Passwords are hashed, and
  left unchanged when blank on edit.
- **File uploads**: `FileUpload` stores one file or a list on a storage disk, with image previews,
  accepted types, and a maximum size, in any form: inside repeater items and builder blocks, and
  in relation manager and action modals. Saving accepts only paths the session uploaded, and
  deletes replaced files. `ImageColumn`, `ImageEntry`, and `FileEntry` show what it stored.
- **Relationships**: relationship selects search the related table as the user types, or
  `preload()` their options, and `create_option_form` creates a related row from a modal.
  `pivot(table)` saves a multiple select's choices in a many-to-many pivot table, and a layout's
  `has_one(table)` saves its fields to a related row.
- **Reactive fields**: `visible_when("status", "published")` shows a field from another field's
  value, in the browser and on the server, where hidden fields are neither validated nor saved.
  `after_state_updated` runs a Rust hook when a live field changes, to fill or work out other
  fields, in any form and inside repeater items (where `../` reaches the outer form), and
  `depends_on("country")` limits a select's options to those of another field.
- **Relation managers**: a `RelationManager` lists an owner record's has-many records below its
  edit form and on its view page, with search, filters, sorting, and pages, and creates, edits,
  and deletes them in a modal form that keeps the foreign key pointing at the owner. Over a pivot
  table, it attaches and detaches many-to-many records; with `associates()`, a has-many manager
  associates existing records that belong to no owner and dissociates them. `relation_groups` puts several managers
  under one tab, and `RecordPage::related("notes")` gives one a page of its own.
- **Resource structure**: a `Cluster` gathers resources and pages under one navigation item, with
  their own sub-navigation and URLs (`/admin/catalog/categories`); `record_sub_navigation` links a
  record's view and edit pages, its related records, and its nested resources; and `parent()` nests
  a resource under a parent record (`/admin/customers/1/addresses`), scoping its queries and new
  records to the parent and checking that the user may view it.
- **View pages and infolists**: a read-only page for each record, with `TextEntry` (text, badge,
  date, money, number, list, markdown, rich text, copyable), `IconEntry`, `ColorEntry`, `KeyValueEntry`, and
  `RepeatableEntry`, and `CodeEntry`, laid out with the same sections, grids, flex rows, and tabs as forms
  (tabs can keep the open one in the URL). Callouts, text, cleaned HTML, images, and empty states show
  in forms and infolists alike, and `RelationTable::make("products")` puts a relation manager's table
  inside the infolist. Entries read related records with dotted names (`category.name`). A resource
  without an infolist gets one mirrored from its form, with option labels in place of stored values.
- **Tables**: searchable and sortable columns (against an allowlist), text, badge, boolean, date,
  money and number formats, descriptions under a value, toggleable columns, editable columns
  (`ToggleColumn`, `CheckboxColumn`, `SelectColumn`, `TextInputColumn`, with rules and the edit policy), select
  (one or several options) and ternary filters, a query builder filter with "and" rules in "or" groups,
  search boxes for single columns, date range filters and filters with forms of their own (`Filter::make("price").form([..])`)
  shown as removable chips, rows as cards on phones or in a grid (`.layout(Split::from(Breakpoint::Md))`,
  `.content_grid(..)`), rows loaded after the page (`.defer_loading()`), polling (`.poll(30)`), row groups (`Group::make("status")`, by day, collapsible), rows that open
  their record, empty states with actions, state kept between visits (`.persist_state()`),
  per-page options, and pagination. `.exportable()` adds a CSV download of the filtered
  rows or the selected ones (fields that look like spreadsheet formulas are defused), and
  `.queue_exports_over(1000)` exports larger ones in a queued job that notifies the user with a
  download link.
  Columns can show summaries under the table (`.summarize(Summary::sum())`, `average`, `min`,
  `max`, `count`) computed over every filtered row.
  `.reorderable("sort_order")` lets users drag rows into order (guarded by `can_reorder`), and
  new records go to the end.
- **Simple resources**: `fn simple() -> bool { true }` manages a small table from its list page,
  creating and editing records in modals.
- **Actions**: custom record actions (in each row's menu and on the view page), bulk actions, and
  header actions, each running an async Rust closure. `Action::replicate()` copies a record with
  its files and relations, and `key_bindings(["mod+shift+a"])` runs an action from the keyboard
  (Ctrl/⌘+S saves any form, and Escape closes modals). An action can ask for confirmation, collect
  validated input in a modal form, and hide itself per record:

    ```rust
    Action::make("restock")
        .form([TextInput::make("quantity").numeric().required().min_value(1.0)])
        .visible(|record| record["status"] != "archived")
        .action(|context| async move {
            let quantity = context.get("quantity").and_then(|value| value.as_i64()).unwrap_or(0);
            context.query().update(Values::new().set("stock", quantity)).await?;
            Ok(())
        })
    ```

- **Login and profile**: `Panel::make().login::<User>()` serves a login page at `/admin/login`,
  sends guests there (and back to the page they asked for), and adds a user menu with a profile
  page (name, email, and password) and sign-out. Add `.registration()` for a sign-up page,
  `.password_reset()` for reset links by email, `.email_verification()` to keep users out
  until they open the link emailed to them, and `.multi_factor_authentication()` for codes from an
  authenticator app, with recovery codes, after the password, or `.email_authentication()` for
  codes sent by email.
- **Several panels**: serve an admin panel and, say, a support panel from one application with
  `PolyPanelServiceProvider::new(admin).panel(support)`, each with its own id, path, resources, and
  colors. `.can_access(|viewer| ..)` keeps a panel to the users it's for, and handlers find their
  panel with the `CurrentPanel` argument.
- **Multi-tenancy**: `.tenant(Tenancy::make("teams"))` puts the team's slug in every URL
  (`/workspace/cairo/tasks`), adds a team switcher to the sidebar, and scopes lists, record
  pages, widgets, exports, and new records to the team. Users can register teams and edit the
  current one, teams can have their own domains, and a billing hook can require a subscription.
  See [docs/tenancy.md](docs/tenancy.md).
- **Authorization**: give the panel your user type with `.login::<User>()` or `.user::<User>()`, then
  decide per viewer and per record with `can_view_any`, `can_create`, `can_view`, `can_edit`, and
  `can_delete`. Buttons the viewer may not use are hidden, the routes answer 403, and bulk deletes
  skip the records the viewer may not delete:

    ```rust
    fn can_delete(&self, viewer: &Viewer, record: &Map<String, Value>) -> bool {
        viewer.user::<User>().is_some_and(|user| user.is_admin) && record["is_active"] == false
    }
    ```

- **Soft deletes**: a resource whose table has a nullable `deleted_at` column returns `true` from
  `soft_deletes()`. Deleting then moves records to the trash; a trashed filter shows them, and they
  can be restored or deleted for good, one by one or in bulk, guarded by `can_restore` and
  `can_force_delete`. Trashed records can be viewed but not edited.
- **Lifecycle hooks**: `mutate_before_create` and `mutate_before_save` change the validated input
  (keys they add are saved too), and `after_create`, `after_save`, `before_delete`, `after_delete`,
  and `after_restore` run async code with the record.
- **Plugins**: a `Plugin` adds its resources, pages, widgets, translations, render hooks, routes,
  migrations, and theme (font, colors, stylesheets) with `Panel::make().plugin(..)`;
  `make:polypanel-plugin Blog` writes one.
- **Testing helpers**: `polypanel::testing::ResourceTest` opens a resource's list, searches, filters,
  and sorts it, fills its forms, and runs its actions, with assertions such as `assert_can_see`
  and `assert_errors`. See [docs/testing.md](docs/testing.md). `CustomField`, `CustomColumn`, and `CustomEntry` render React
  components a plugin registers with `registerPlugin`, and render hooks place components in the
  sidebar, top bar, page content, and login page.
- **Custom pages and navigation**: a `CustomPage` (slug, title, Inertia component, async props,
  and `can_access`) is served at `/{panel}/{slug}` inside the panel's layout and navigation.
  `NavigationItem::make("Storefront", "/").open_in_new_tab()` adds links, and
  `.navigation_groups(["Shop", "Insights"])` orders the groups.
- **Global search**: a search box in the top bar (focus it with `/` or Ctrl+K) finds records in
  every resource's `globally_searchable_attributes` (the record title by default, related columns
  included), shows `global_search_details` under each result, and opens its view or edit page.
- **Dashboard widgets**: `Stat::count`, `Stat::sum`, and `Stat::avg` cards; bar, line, pie, doughnut,
  radar, and polar area charts grouped by a column or by day or month; scatter and bubble charts
  with a point per row; charts that mirror in right-to-left languages; short tables of a resource's records
  that link to their view pages; dashboard filters (`.dashboard_filters([..])`) that widgets read
  with `.filtered(..)`; widgets that reload on their own (`.polling(10)`); and `CustomWidget`s
  whose React component a plugin registers with `registerWidget`:

    ```rust
    Panel::make()
        .widgets([Stat::count("Products", "products").icon("shopping-bag")])
        .widget(Chart::line("New customers", "customers").per_day("created_at", 14))
        .widget(
            Chart::bar("Stock by category", "products")
                .group_by("category_id")
                .relationship("categories", "name")
                .sum("stock"),
        )
        .widget(
            TableWidget::make("Latest products", "products")
                .columns([TextColumn::make("name"), TextColumn::make("price").money("USD")])
                .sort("created_at", true)
                .limit(5),
        )
    ```

- **Imports**: `table.importer(Importer::make().columns([..]))` adds an Import button. The user
  uploads a CSV file and matches its columns, with guesses and an example file. A queued job
  casts, validates, and saves each row (creating or updating, by `.update_existing("sku")`), and
  reports the result in the bell with a CSV of the rows that failed. `polypanel:imports-table` writes
  the tables' migration.
- **Notifications**: success toasts through Inertia flash data, and database notifications under
  a bell in the top bar (`.database_notifications()`): an unread count that polls for new ones,
  or `.broadcast_notifications()` to push them over a server-sent event stream as they are saved,
  read and unread state, and links or buttons in each notification. Send one with
  `Notification::make().title("..").success().send_to(user.id)`, or from a Laravel
  `#[notification]` through the `Database` channel. `polypanel:notifications-table` writes the
  table's migration.

## Theme and dark mode

Import PolyPanel's theme after Tailwind in your CSS entry:

```css
@import 'tailwindcss';
@import '@polypanel/react/theme.css';
```

The top bar's theme menu switches between light, dark, and the system setting, and remembers the
choice in the browser. To avoid a flash of the light theme, add this to your HTML template's
`<head>`:

```html
<script>
    (function () {
        var theme = localStorage.getItem('polypanel.theme');
        if (theme === 'dark' || (theme !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches)) {
            document.documentElement.classList.add('dark');
        }
    })();
</script>
```

## Localization and right-to-left layouts

PolyPanel ships English, Arabic, French, and Spanish. Pick the panel's default language and the ones users can switch to,
and add translations for your own labels:

```rust
Panel::make()
    .locale("en")
    .locales(["en", "ar", "fr", "es"])
    .translations("ar", [("Products", "المنتجات"), ("Price", "السعر")])
```

With more than one locale the top bar shows a language menu, which stores the choice in the
session. PolyPanel translates its own interface, plus the resource labels, field labels, columns, and
navigation groups it finds in a panel's translations. Arabic, Hebrew, Persian and Urdu pages are
laid out right to left: PolyPanel sets `<html lang dir>`, and every component uses logical
(start/end) spacing, so nothing needs mirroring by hand.

In your own pages, `useT()` from `@polypanel/react` translates a string with the panel's translations,
replacing `:name` placeholders:

```tsx
const t = useT();
t('Showing :count products', { count: 5 });
```

## Repository layout

```text
backends/laravel-rust/     The Rust crate (`polypanel`): panel, resources, forms, tables, widgets, SchemaEngine, Dynamic Data Engine
backends/laravel-php/      The Laravel PHP package (`polypanel/laravel`): Eloquent resources, SchemaEngine, Dynamic Data Engine
backends/laravel-go/       Planned Go backend (shares the same Canonical JSON Protocol)
packages/polypanel-react/  The shared Inertia + React 19 + Tailwind pages and components (`@polypanel/react`)
demos/laravel-rust/        A Laravel for Rust app (SQLite) with admin, support, and multi-tenant workspace panels
demos/laravel-php/         A Laravel PHP demo app showcasing PHP resources and dynamic modules
website/                   Custom documentation website
```

## Running the demos

### Laravel for Rust demo

```shell
npm install
cd demos/laravel-rust
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate --seed
npm run build
cargo run -- serve   # http://localhost:8000/admin, as test@example.com / password
```

### Laravel PHP demo

```shell
cd demos/laravel-php
composer install
npm install && npm run build
php artisan migrate --seed
php artisan serve
```

## Tests

```shell
# Rust workspace (crate + demo integration tests)
cargo test --workspace --features polypanel/sqlite

# Laravel PHP package
composer --working-dir=backends/laravel-php test

# Frontend TypeScript check & build
npm run types:check --workspace demos/laravel-rust
```

The Rust demo's HTTP tests (`demos/laravel-rust/tests/admin.rs`) cover the dashboard, searching,
sorting, filtering, validation, creating, editing, deleting, bulk deleting, view pages, actions,
policies, hooks, login, soft deletes, dashboard widgets, global search, table extras, custom pages,
reactive fields, relation managers, plugins, file uploads, relationships, and localization in
Arabic, French, and Spanish; `demos/laravel-rust/tests/tenancy.rs` and `tenant_pages.rs` cover
multi-tenancy, `mfa.rs` and `email_codes.rs` multi-factor authentication, `live_notifications.rs`
notifications pushed as they are saved, `plugins.rs` plugin routes, migrations, and themes, and
`resource_testing.rs` uses PolyPanel's testing helpers. PHP feature tests live in
`backends/laravel-php/tests/Feature/`.

## Roadmap

[docs/roadmap.md](docs/roadmap.md) records the four phases that brought PolyPanel close to Filament:
complete authentication and editable columns, advanced forms and tables, notifications and
import, and the framework: several panels, multi-tenancy, multi-factor authentication, plugins,
testing helpers, and publishing. All four are done; phase 5 lists what PolyPanel still lacks next to
Filament, from panel logos and action groups to a query builder filter.

## Releases

PolyPanel hasn't been published to crates.io or npm yet; until then, install it from GitHub as above.
[CHANGELOG.md](CHANGELOG.md) records what changes in each version, and
[docs/releasing.md](docs/releasing.md) is the release checklist. The documentation is also published
at [polypanel.github.io](https://polypanel.github.io), from
[polypanel/polypanel.github.io](https://github.com/polypanel/polypanel.github.io).

## License

PolyPanel is open-source software licensed under the [MIT license](LICENSE.md).
