# Getting started

Tram needs a Laravel for Rust application with Inertia and React (the starter kit's setup), and a
database.

## Install

1. Add the crate. Tram uses whichever database driver your application enables on `laravel-rust`:

    ```toml
    [dependencies]
    tramrs = { git = "https://github.com/tramrs/tramrs" }
    ```

2. Add the React package with `npm install github:tramrs/react` (a read-only copy of
   `packages/tramrs-react` in this repository), then import its theme and let Tailwind scan it in
   `resources/css/app.css`:

    ```css
    @import 'tailwindcss';
    @import '@tramrs/react/theme.css';

    @source '../../node_modules/@tramrs/react/src';
    ```

3. Add the service provider in `src/app.rs`. It serves the panel and adds Tram's console commands:

    ```rust
    use tram::prelude::*;

    Application::configure().with_providers(|providers| {
        providers.add(TramServiceProvider::new(Panel::make().build()));
    })
    ```

4. Run the installer:

    ```shell
    cargo run -- tram:install
    ```

    It writes one-line page files in `resources/js/pages/Tram` so Inertia and Vite can find Tram's
    pages, and a panel in `src/admin/mod.rs`. Add `pub mod admin;` to `src/lib.rs` and serve
    `crate::admin::panel()` from the provider.

## Your first resource

Migrate the table first, then generate a resource from its columns:

```shell
cargo run -- make:tram-resource Product --generate
```

This writes `src/admin/products.rs` and registers it in the panel. Build the frontend and open
`/admin/products`. The generated form and table are a starting point: change the fields, labels
and columns as described in [Forms](forms.md) and [Tables](tables.md).

| Command | What it writes |
| --- | --- |
| `tram:install` | The page files and `src/admin/mod.rs` |
| `make:tram-resource Product` | `src/admin/products.rs`, for the `products` table |
| `make:tram-resource Person --table people` | A resource for a table that isn't the model's plural |
| `make:tram-resource Product --generate` | A form and table built from the table's columns |
| `make:tram-resource Tag --simple` | A [simple resource](resources.md#simple-resources), managed in modals |
| `make:tram-page SalesOverview` | `src/admin/sales_overview.rs` and `resources/js/pages/Admin/SalesOverview.tsx` |
| `make:tram-plugin Blog` | `src/admin/blog.rs` and `resources/js/plugins/blog.tsx`, a [plugin](plugins.md) |
| `tram:notifications-table` | A migration for the `notifications` table of [database notifications](notifications.md) |
| `tram:imports-table` | A migration for the `imports` and `failed_import_rows` tables of [imports](imports.md) |
| `tram:exports-table` | A migration for the `exports` table of [queued exports](tables.md#queued-exports) |
| `tram:mfa-table` | A migration for the users table's [multi-factor authentication](panels.md#multi-factor-authentication) columns |

`--generate` picks toggles for booleans, numeric inputs for numbers, date pickers for dates,
text areas for long text, and a relationship select with a `category.name` column for a
`category_id` foreign key. It leaves out the key, timestamps, `deleted_at`, and passwords.

The generators never overwrite a file unless you pass `--force`. Without the service provider,
add the commands yourself:

```rust
Application::configure().with_commands(|commands, _| tram::commands::register(commands))
```
