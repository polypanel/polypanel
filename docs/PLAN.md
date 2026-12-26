# PolyPanel — Master Architecture & Development Plan

PolyPanel is a **Hybrid, Schema-Driven Admin & Module Platform** (Rust + Laravel/PHP + React/Vue)
that supports two first-class registration modes side by side in the same panel:

1. **Traditional Mode (Filament-style, Code-First):** Define `Resource`, `Form`, `Table`, and
   `Infolist` directly in Rust or PHP backed by standard relational tables/models.
2. **SchemaEngine Mode (Dynamic, JSON-First):** Define or build modules visually via the **Module
   Builder** (and later assisted by **AI**), stored as versioned canonical JSON in
   `polypanel_schemas` and persisted in a unified dynamic store (`dynamic_records`) — with zero
   per-module migrations.

The project is organized into **two major stages**:

- **Stage 1:** Foundation & Compile Engine (preparation, dual-backend parity, and `SchemaEngine`
  compilation pipeline).
- **Stage 2:** Automatic Module Creation via **Visual Builder** first, followed by **integrating AI
  into the Builder**.

---

## Stage 1: Foundation & Compile Engine

**Goal:** Establish a rock-solid core in Rust and Laravel/PHP, separate documentation cleanly, and
build the compile-time `SchemaEngine` (`Scanners → Filters → Versioned Drivers`) so all schemas
share one canonical JSON contract.

### 1.1 Core Panels & Traditional CRUD (Rust + Laravel + React) ✅ Done
- **Rust (`crates/polypanel`):** Complete Filament-style admin panels (forms, reactive fields,
  tables, infolists, actions, auth/MFA, multi-tenancy, notifications, imports/exports, plugins,
  Arabic/RTL, dark mode).
- **Frontend (`packages/polypanel-react`):** Single Inertia + React 19 + Tailwind CSS renderer that
  consumes canonical JSON props from any backend.
- **Laravel/PHP (`laravel/`):** Core `Panel`, `Resource`, `Form`, `Table`, `Infolist`, `Stat`
  widgets, automatic validation, `SoftDeletes`, inline editable columns, localization/RTL, Artisan
  generators (`polypanel:install`, `make:polypanel-resource`), Laravel 11/12/13 support, and
  `demo-laravel/` demo app.
- **Separated Documentation:** Rust guides in `docs/*.md`, dedicated PHP/Laravel guides in
  `docs/php/`, and engine docs in `docs/engine.md`.

### 1.2 Compile Engine (`SchemaEngine`) — Rust & Laravel ✅ Done
Inspired by `o-engine`'s `Compile Pipeline` with modern improvements (DI/Octane-safe, SHA-256
deduplication, version history, and source protection):
- **Storage Drivers (`SchemaDriver`):**
  - `DatabaseDriver` (`polypanel_schemas` table with `schema_key`, `schema_version`, `schema_hash`,
    `source`, `status`, `schema_json` + in-memory read memoization).
  - `CacheDriver` (Laravel) and `MemoryDriver` / `ArrayDriver` (testing & lightweight runtimes).
- **Scanners (`SchemaScanner`):**
  - `PanelResourceScanner` (compiles code-defined Panels & Resources into canonical JSON).
  - `JsonDirectoryScanner` (compiles declarative `schemas/*.json` files).
- **Filters (`SchemaFilter`):** Pluggable transformation & validation pipeline before persistence.
- **Source Protection:** `polypanel:compile` updates `source = "code"` schemas and automatically
  protects `source = "builder"` and `source = "ai"` schemas unless `--force` is passed.
- **CLI Commands (both Rust & Laravel):**
  - `polypanel:schemas-table` — publishes the `polypanel_schemas` migration.
  - `polypanel:compile [--force]` — scans, filters, hashes, and persists schemas.
  - `polypanel:schemas [--source=...]` — inspects compiled schemas, versions, and hashes.

### 1.3 Stage 1 Completion Items ✅ Done
- [x] **Canonical JSON Schema Specification (`docs/protocol.md`):** Formalized the shared JSON
  Schema contract across Rust, Laravel, and `@polypanel/react`.
- [x] **`SchemaLinter` Filter:** Built-in declarative linter in both Laravel and Rust validating
  field paths, types, `visibleWhen` targets, and rejecting executable strings during compile and
  runtime registration.
- [x] **Compiled-Schema Runtime Caching:** Added `Panel::useCompiledSchemas()` so `ResourceController`
  reads pre-compiled `form` / `table` / `infolist` schemas from `SchemaEngine` with automatic live
  fallback.
- [x] **CI Integration:** Added PHPUnit (`backends/laravel-php`) job alongside Rust and Frontend
  jobs in `.github/workflows/ci.yml`.

---

## Stage 2: Automatic Module Builder → AI Integration

**Goal:** Enable creating complete, working modules automatically **without writing code or running
migrations** — starting with a **Visual Module Builder** (deterministic, human-controlled), and then
plugging **AI** directly into that Builder once the schema and runtime are battle-tested.

### 2.1 Dynamic Data Engine (`->dynamicModules()`) ✅ Done
Turn any published schema in `polypanel_schemas` into a live CRUD module:
- [x] **Unified Dynamic Storage (`polypanel:dynamic-tables`):**
  - `dynamic_records` (`id`, `schema_key`, `schema_version`, `tenant_id`, `context`, `payload` JSON,
    `meta`, timestamps, soft deletes).
  - `dynamic_record_indexes` (`record_id`, `schema_key`, `field_path`, `val_string`, `val_number`,
    `val_date`) for fast search, sort, filtering, and aggregation on `indexed: true` fields across
    SQLite, MySQL, and Postgres.
- [x] **`SchemaValidatorNormalizer`:** Compiles server-side validation rules from the stored
  `schema_json`, strips unknown fields, and normalizes types (never trusts client-submitted schemas).
- [x] **`DynamicRecordStore`:** Full CRUD, search, filter, sort, pagination, and soft deletes over
  `dynamic_records` accelerated by `dynamic_record_indexes`.
- [x] **Hybrid Routing (`->dynamicModules()`):** Traditional `Resource` classes take precedence; any
  other `slug` resolves to a published schema in `SchemaEngine` and renders using the exact same
  `@polypanel/react` pages (`ListRecords`, `CreateRecord`, `EditRecord`, `ViewRecord`).
- [x] **Reindex CLI (`polypanel:reindex [schema_key]`):** Rebuilds `dynamic_record_indexes` when
  indexed fields change.

### 2.2 Visual Module Builder (No AI Yet — Pure Builder)
A dedicated visual studio inside PolyPanel that outputs `CanonicalJsonSchema` with
`source = "builder"`:
- [ ] **Module Studio UI (`@polypanel/react`):**
  - Create/edit module metadata (key, label, icon, navigation group).
  - Add, reorder, and configure **Form fields** (type, label, validation rules, `indexed`,
    `visibleWhen`, sections/grids).
  - Configure **Table columns & filters** and **Dashboard widgets** (`Stat`, `Chart`).
- [ ] **Safe Lifecycle (`Draft → Preview → Publish → Rollback`):**
  - Save builder edits as `status = "draft"`.
  - Live **Sandbox Preview** using `@polypanel/react` before publishing.
  - One-click **Publish** (`status = "published"`) and **Rollback** to any previous
    `schema_version`.
- [ ] **Declarative Logic (No `eval`):**
  - Safe `computed` fields (Expression AST evaluated on client and server).
  - Declarative `workflows` (state machine transitions rendered as action buttons).
  - Version `upcast` rules (`rename`, `defaults`) so `v1` records work seamlessly in `v2` UIs.
- [ ] **Hybrid Relationships & Actions:**
  - Link dynamic modules to other dynamic modules (`dynamic:suppliers`) or to real Eloquent/SQL
    models (`model:User`).
  - Built-in `Actions`, `Auth/Profile`, and `FileUpload` working across both code and builder
    modules.
- [ ] **Eject to Code (`polypanel:eject <schema_key>`):**
  - Converts any mature builder module into a real Migration + Model + `Resource` class and migrates
    its records out of `dynamic_records` when dedicated SQL performance is needed.

### 2.3 Integrating AI into the Visual Builder
Once the Visual Builder and Dynamic Data Engine are stable, AI plugs in as a **co-pilot inside the
Builder** (never bypassing validation or publishing directly without review):
- [ ] **AI Synthesizer Contract:** Strict JSON Schema + system prompt allowing an LLM to generate a
  complete `CanonicalJsonSchema` from natural language (Arabic or English).
- [ ] **Self-Healing Linter Loop:** AI output is validated by `SchemaLinter`; any errors are fed back
  to the model automatically until the schema is valid.
- [ ] **Incremental AI Patching (`AI Patch`):** Instead of regenerating the whole schema on follow-up
  requests (e.g., *"add an expiry date field and a status filter"*), AI outputs structured patches
  applied to the current draft in the Builder, producing a clean `v2`.
- [ ] **Human-in-the-Loop Publishing:** AI saves into the Builder as a `draft` (`source = "ai"`),
  where the user can visually tweak any field/column, preview it, and click **Publish**.

### 2.4 Governance, Multi-Frontend & Release
- [ ] **Governance:** `tenant_id` isolation across `polypanel_schemas` and `dynamic_records`,
  field-level RBAC, and automatic `dynamic_record_revisions` audit trail.
- [ ] **Vue 3 Support:** Extract framework-agnostic TypeScript logic into `@polypanel/core` and
  build `@polypanel/vue` on top of the exact same JSON contract.
- [ ] **Publishing:** Subtree split `laravel/` to `polypanel/laravel-php` (`polypanel/laravel` on Packagist), publish
  `polypanel` (crates.io) and `@polypanel/react` / `@polypanel/vue` (npm), and later add `go/`.
