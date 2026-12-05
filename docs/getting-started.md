# Getting started

FRS needs a Laravel for Rust application with Inertia and React (the starter kit's setup), and a
database.

## Install

1. Add the crate. FRS uses whichever database driver your application enables on `laravel-rust`:

    ```toml
    [dependencies]
    frs = { git = "https://github.com/komtcho/frs" }
    ```

2. Add the React package (`packages/frs-react` in this repository) to your frontend as
   `@frs/react`, then import its theme and let Tailwind scan it in `resources/css/app.css`:

    ```css
    @import 'tailwindcss';
    @import '@frs/react/theme.css';

    @source '../../node_modules/@frs/react/src';
    ```

3. Add the service provider in `src/app.rs`. It serves the panel and adds FRS's console commands:

    ```rust
    use frs::prelude::*;

    Application::configure().with_providers(|providers| {
        providers.add(FrsServiceProvider::new(Panel::make().build()));
    })
    ```

4. Run the installer:

    ```shell
    cargo run -- frs:install
    ```

    It writes one-line page files in `resources/js/pages/Frs` so Inertia and Vite can find FRS's
    pages, and a panel in `src/admin/mod.rs`. Add `pub mod admin;` to `src/lib.rs` and serve
    `crate::admin::panel()` from the provider.

## Your first resource

Migrate the table first, then generate a resource from its columns:

```shell
cargo run -- make:frs-resource Product --generate
```

This writes `src/admin/products.rs` and registers it in the panel. Build the frontend and open
`/admin/products`. The generated form and table are a starting point: change the fields, labels
and columns as described in [Forms](forms.md) and [Tables](tables.md).

| Command | What it writes |
| --- | --- |
| `frs:install` | The page files and `src/admin/mod.rs` |
| `make:frs-resource Product` | `src/admin/products.rs`, for the `products` table |
| `make:frs-resource Person --table people` | A resource for a table that isn't the model's plural |
| `make:frs-resource Product --generate` | A form and table built from the table's columns |
| `make:frs-page SalesOverview` | `src/admin/sales_overview.rs` and `resources/js/pages/Admin/SalesOverview.tsx` |

`--generate` picks toggles for booleans, numeric inputs for numbers, date pickers for dates,
text areas for long text, and a relationship select with a `category.name` column for a
`category_id` foreign key. It leaves out the key, timestamps, `deleted_at`, and passwords.

The generators never overwrite a file unless you pass `--force`. Without the service provider,
add the commands yourself:

```rust
Application::configure().with_commands(|commands, _| frs::commands::register(commands))
```
