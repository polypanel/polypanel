# Getting started

PolyPanel needs a Laravel for Rust application with Inertia and React (the starter kit's setup), and a
database.

## Install

1. Add the crate. PolyPanel uses whichever database driver your application enables on `laravel-rust`:

    ```toml
    [dependencies]
    polypanel = { git = "https://github.com/polypanel/polypanel" }
    ```

2. Add the React package with `npm install github:polypanel/react` (a read-only copy of
   `packages/polypanel-react` in this repository), then import its theme and let Tailwind scan it in
   `resources/css/app.css`:

    ```css
    @import 'tailwindcss';
    @import '@polypanel/react/theme.css';

    @source '../../node_modules/@polypanel/react/src';
    ```

3. Add the service provider in `src/app.rs`. It serves the panel and adds PolyPanel's console commands:

    ```rust
    use polypanel::prelude::*;

    Application::configure().with_providers(|providers| {
        providers.add(PolyPanelServiceProvider::new(Panel::make().build()));
    })
    ```

4. Run the installer:

    ```shell
    cargo run -- polypanel:install
    ```

    It writes one-line page files in `resources/js/pages/PolyPanel` so Inertia and Vite can find PolyPanel's
    pages, and a panel in `src/admin/mod.rs`. Add `pub mod admin;` to `src/lib.rs` and serve
    `crate::admin::panel()` from the provider.

## Your first resource

Migrate the table first, then generate a resource from its columns:

```shell
cargo run -- make:polypanel-resource Product --generate
```

This writes `src/admin/products.rs` and registers it in the panel. Build the frontend and open
`/admin/products`. The generated form and table are a starting point: change the fields, labels
and columns as described in [Forms](forms.md) and [Tables](tables.md).

| Command | What it writes |
| --- | --- |
| `polypanel:install` | The page files and `src/admin/mod.rs` |
| `make:polypanel-resource Product` | `src/admin/products.rs`, for the `products` table |
| `make:polypanel-resource Person --table people` | A resource for a table that isn't the model's plural |
| `make:polypanel-resource Product --generate` | A form and table built from the table's columns |
| `make:polypanel-resource Tag --simple` | A [simple resource](resources.md#simple-resources), managed in modals |
| `make:polypanel-page SalesOverview` | `src/admin/sales_overview.rs` and `resources/js/pages/Admin/SalesOverview.tsx` |
| `make:polypanel-plugin Blog` | `src/admin/blog.rs` and `resources/js/plugins/blog.tsx`, a [plugin](plugins.md) |
| `polypanel:notifications-table` | A migration for the `notifications` table of [database notifications](notifications.md) |
| `polypanel:imports-table` | A migration for the `imports` and `failed_import_rows` tables of [imports](imports.md) |
| `polypanel:exports-table` | A migration for the `exports` table of [queued exports](tables.md#queued-exports) |
| `polypanel:mfa-table` | A migration for the users table's [multi-factor authentication](panels.md#multi-factor-authentication) columns |

`--generate` picks toggles for booleans, numeric inputs for numbers, date pickers for dates,
text areas for long text, and a relationship select with a `category.name` column for a
`category_id` foreign key. It leaves out the key, timestamps, `deleted_at`, and passwords.

The generators never overwrite a file unless you pass `--force`. Without the service provider,
add the commands yourself:

```rust
Application::configure().with_commands(|commands, _| polypanel::commands::register(commands))
```
