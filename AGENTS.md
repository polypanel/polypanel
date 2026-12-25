# PolyPanel Agent & Contributor Guide

Before making architectural decisions or adding features, read:

1. [`DNA.md`](DNA.md) — The project constitution, positioning (modern polyglot alternative to FilamentPHP), 7 non-negotiable genes, and the 5-question PR gate.
2. [`docs/PLAN.md`](docs/PLAN.md) — The two-stage master architecture plan (Compile Engine → Dynamic Data Engine → Visual Builder → AI Co-Pilot).
3. [`docs/protocol.md`](docs/protocol.md) — The Canonical JSON Protocol (`v1`) shared across all backends and frontends.

---

## Repository Layout

| Path | Description |
| :--- | :--- |
| `backends/laravel-rust/` | Tier-1 Rust crate (`polypanel`) for Laravel for Rust |
| `backends/laravel-php/` | Tier-1 PHP package (`polypanel/laravel`) for Laravel 11/12/13 |
| `backends/laravel-go/` | Planned Go backend (deferred until core conformance & Builder milestones) |
| `packages/polypanel-core/` | Framework-agnostic protocol types, condition engine, schema linter, i18n, and shortcut helpers (`@polypanel/core`) |
| `packages/polypanel-react/` | Shared Inertia + React 19 + Tailwind renderer (`@polypanel/react`) |
| `protocol/conformance/` | Formal JSON Schema (`v1`) and cross-language valid/invalid fixtures verified by Rust, PHP, and Vitest |
| `demos/laravel-rust/` | Full Laravel for Rust demo app and Rust HTTP/integration test suite |
| `demos/laravel-php/` | Laravel PHP demo app |
| `docs/` | Guides (`docs/*.md`, `docs/php/*.md`, `docs/protocol.md`, `docs/engine.md`) |
| `website/` | Custom English-only documentation website |

---

## Non-Negotiable Engineering Rules

- **Respect `DNA.md`:** Never introduce executable code strings (`<script`, `javascript:`, `eval(`, `new Function(`) into schemas, never trust client-submitted schemas, and never bypass `SchemaLinter`.
- **RTL & Dark Mode First:** Use logical Tailwind classes (`ms-*`, `me-*`, `ps-*`, `pe-*`, `start-*`, `end-*`, `text-start`) in `packages/polypanel-react/` — never physical `ml-*`/`mr-*` when direction matters.
- **Transactional Integrity:** Whenever mutating both `dynamic_records` and `dynamic_record_indexes`, execute inside a database transaction.
- **Keep Protocol Parity:** Changes to the Inertia/JSON payload must stay backward-compatible with `docs/protocol.md` and work for both `backends/laravel-php` and `backends/laravel-rust`.
- **No Unnecessary Churn:** Preserve existing comments, docstrings, and conventions unrelated to your task.

---

## Verification Commands

Run the relevant checks before finishing any change:

### Rust (`backends/laravel-rust` & `demos/laravel-rust`)
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --features polypanel/sqlite -- -D warnings
cargo test --workspace --features polypanel/sqlite
```

### PHP (`backends/laravel-php`)
```bash
composer --working-dir=backends/laravel-php test
# or directly:
backends/laravel-php/vendor/bin/phpunit -c backends/laravel-php/phpunit.xml
```

### Frontend (`packages/polypanel-core`, `packages/polypanel-react` & `demos/laravel-rust`)
```bash
npm test
npm run types:check --workspace demos/laravel-rust
npm run build --workspace demos/laravel-rust
```
