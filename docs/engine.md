# Schema Engine & Dynamic Modules

PolyPanel's `polypanel::engine` module provides a compile-time and runtime schema pipeline
(`Scanners → Filters → SchemaDriver`) shared across both the Rust crate and `polypanel/laravel`.

## Commands

```shell
cargo run -- polypanel:schemas-table         # migration for `polypanel_schemas`
cargo run -- polypanel:compile               # compile resources and `schemas/*.json`
cargo run -- polypanel:compile --force       # overwrite AI/builder-managed schemas
cargo run -- polypanel:schemas               # list compiled schemas and versions
cargo run -- polypanel:schemas --source ai   # filter by source (`code`, `ai`, `builder`)
```

## Drivers

- `DatabaseDriver`: stores versioned canonical JSON schemas in `polypanel_schemas` with SHA-256
  hash deduplication and in-memory read memoization.
- `MemoryDriver`: thread-safe in-memory store for tests and lightweight runtimes.

In a [tenant panel](tenancy.md), both keep each tenant's schemas apart. Schemas compiled from code
are shared by every tenant until one saves its own version.

## Runtime & AI schemas

```rust
use std::sync::Arc;
use polypanel::prelude::*;
use serde_json::json;

let driver = Arc::new(DatabaseDriver::default());
let engine = SchemaEngine::new(driver);

engine
    .register_schema("admin.supplier_eval", json!({ "fields": [] }), "ai", "draft")
    .await?;
```

Schemas with `source = "ai"` or `source = "builder"` are automatically protected during
`polypanel:compile` unless `--force` is passed.
