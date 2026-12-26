# PolyPanel

Filament-style admin panels for [Laravel for Rust](https://github.com/laravel/rust).

Declare a resource's **form** and **table** in Rust with a fluent API you already know from
[Filament](https://filamentphp.com). PolyPanel serves the list, create, edit, and view pages through
[Inertia](https://inertiajs.com) and renders them with the React components of
[`@polypanel/react`](https://github.com/polypanel/react).

> This repository is a read-only copy of `crates/polypanel` in
> [polypanel/polypanel](https://github.com/polypanel/polypanel), updated on every push. Please open issues and
> pull requests there.

## Install

```toml
[dependencies]
polypanel = { git = "https://github.com/polypanel/laravel-rust" }
```

The crate is `polypanel`; code imports it as `polypanel`:

```rust
use polypanel::prelude::*;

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

Read the [getting started guide](https://github.com/polypanel/polypanel/blob/HEAD/docs/getting-started.md)
for the service provider, the React package, and `polypanel:install`, and the
[guides](https://github.com/polypanel/polypanel/blob/HEAD/docs/README.md) for forms, tables, view pages,
actions, relation managers, and more.

## License

MIT
