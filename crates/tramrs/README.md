# Tram

Filament-style admin panels for [Laravel for Rust](https://github.com/laravel/rust).

Declare a resource's **form** and **table** in Rust with a fluent API you already know from
[Filament](https://filamentphp.com). Tram serves the list, create, edit, and view pages through
[Inertia](https://inertiajs.com) and renders them with the React components of
[`@tramrs/react`](https://github.com/tramrs/react).

> This repository is a read-only copy of `crates/tramrs` in
> [tramrs/tramrs](https://github.com/tramrs/tramrs), updated on every push. Please open issues and
> pull requests there.

## Install

```toml
[dependencies]
tramrs = { git = "https://github.com/tramrs/tram" }
```

The crate is `tramrs`; code imports it as `tram`:

```rust
use tram::prelude::*;

pub struct ProductResource;

impl Resource for ProductResource {
    fn model_table(&self) -> &str {
        "products"
    }

    fn form(&self, form: Form) -> Form {
        form.schema([
            TextInput::make("name").required().max_length(120),
            TextInput::make("price").numeric().prefix("$"),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table.columns([
            TextColumn::make("name").searchable().sortable(),
            TextColumn::make("price").money("USD"),
        ])
    }
}
```

Read the [getting started guide](https://github.com/tramrs/tramrs/blob/HEAD/docs/getting-started.md)
for the service provider, the React package, and `tram:install`, and the
[guides](https://github.com/tramrs/tramrs/blob/HEAD/docs/README.md) for forms, tables, view pages,
actions, relation managers, and more.

## License

MIT
