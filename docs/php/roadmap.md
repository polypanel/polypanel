# PolyPanel Laravel — Master Plan (Hybrid & AI-Native Dynamic JSON Engine)

This is the main architectural roadmap for `polypanel/laravel`: a **Hybrid Admin & AI-Native Dynamic
JSON Engine** where code-defined Laravel Resources and AI/Builder-synthesized Dynamic Modules share
one `SchemaEngine`, one Canonical JSON contract, and one [`@polypanel/react`](../../packages/polypanel-react)
renderer.

---

## Phase 1: Core & CRUD MVP ✅ (Done)

- `Panel`, `PanelRegistry`, `PolyPanel` facade, `PolyPanelServiceProvider`, `EnsurePanelAccess`
- Eloquent `Resource` base class with authorization hooks, lifecycle hooks inside `DB::transaction()`,
  and automatic `SoftDeletes`
- Core `Form` fields (`TextInput`, `Textarea`, `Select`, `Toggle`, `Checkbox`, `DatePicker`,
  `DateTimePicker`, `TimePicker`, `Hidden`), layouts (`Section`, `Grid`), automatic Laravel
  validation, and `visibleWhen`
- Core `Table` (`TextColumn`, `IconColumn`, inline `ToggleColumn` & `SelectColumn`, `SelectFilter`,
  `TernaryFilter`, `trashed`, search, sort, pagination, bulk delete)
- `Infolist` (`TextEntry`, `IconEntry`) with automatic form mirroring on `ViewRecord`
- Dashboard `Stat` widgets (`count`, `sum`, `avg`, `make`), localization + Arabic RTL, Artisan
  generators (`polypanel:install`, `make:polypanel-resource`), `demo-laravel/` app, and PHPUnit suite

---

## Phase 2: Schema Engine & Compile Pipeline ✅ (Done)

- Octane-safe, DI-managed `SchemaEngine` (`Scanners → Filters → Driver`)
- Versioned `SchemaDriver` contract with `SHA-256` hash deduplication and `source` protection
  (`code` compiles never overwrite `ai` or `builder` schemas unless `--force` is passed)
- Drivers: `DatabaseDriver` (`polypanel_schemas` table + read memoization), `CacheDriver`, and
  `ArrayDriver`
- Scanners: `PanelResourceScanner` (compiles PHP resources) and `JsonDirectoryScanner` (compiles
  `schemas/*.json`)
- Artisan CLI: `polypanel:schemas-table`, `polypanel:compile`, and `polypanel:schemas`

---

## Phase 3: Dynamic Data Engine & Runtime Modules (Next)

Turn any schema stored in `polypanel_schemas` into a full working CRUD module with zero per-module
database tables:

| # | Item | Scope |
| --- | --- | --- |
| 3.1 | **Unified Dynamic Tables** | Migration command `polypanel:dynamic-tables` creating `dynamic_records` (`id`, `schema_key`, `schema_version`, `tenant_id`, `context`, `payload` JSON, `meta`, timestamps, soft deletes) and `dynamic_record_indexes` (`record_id`, `schema_key`, `field_path`, `val_string`, `val_number`, `val_date`) |
| 3.2 | **SchemaValidatorNormalizer** | Dynamic rule compiler & payload sanitizer that validates submissions against the stored `schema_json`, strips unknown fields, and normalizes types |
| 3.3 | **DynamicRecordStore** | CRUD + search, sort, filter, pagination, and aggregations over `dynamic_records` accelerated by `dynamic_record_indexes` for `indexed: true` fields |
| 3.4 | **DynamicResourceController & HydrationComposer** | Serves any published dynamic schema directly through `@polypanel/react` (`ListRecords`, `CreateRecord`, `EditRecord`, `ViewRecord`) alongside regular PHP resources in the same sidebar |
| 3.5 | **Reindex CLI** | `php artisan polypanel:reindex [schema_key]` to rebuild `dynamic_record_indexes` whenever indexed fields change |

---

## Phase 4: AI Module Synthesizer & Declarative Logic

Make AI-generated modules reliable, previewable, and safe in production:

| # | Item | Scope |
| --- | --- | --- |
| 4.1 | **SchemaLinter (Validation Filter)** | Strict declarative linter verifying field paths, types, validation rules, and widget `dataSource` bindings before any AI schema is saved |
| 4.2 | **AI Synthesizer Contract & Patch API** | Strict JSON Schema + prompt contract for generating new modules and applying incremental `AI Patch` updates (`add_field`, `update_validation`, `add_widget`) to create `v2` cleanly |
| 4.3 | **Draft → Preview → Publish Flow** | Sandbox preview of AI-synthesized schemas with sample data before publishing to live users, plus one-click rollback to any previous `schema_version` |
| 4.4 | **Safe Declarative Logic** | `computed` fields via safe Expression AST (no `eval`), declarative `workflows` (state machine transitions), and `upcast` rules for reading older `v1` records in `v2` UIs |

---

## Phase 5: Hybrid Power Features (Code + Dynamic Parity)

Features that work seamlessly across both Eloquent Resources and Dynamic Modules:

| # | Item | Scope |
| --- | --- | --- |
| 5.1 | **Actions & Workflows** | Record, bulk, and header `Action`s, `ActionGroup`, `Action::replicate()`, confirmation & form modals, and automatic workflow transition buttons |
| 5.2 | **Hybrid Relationships** | `Select::relationship()` and `RelationManager` supporting both `dynamic ↔ dynamic` links and `dynamic ↔ Eloquent Model` links |
| 5.3 | **Built-in Auth, Profile & File Uploads** | `Panel::login()`, `registration()`, `EditProfile`, and `FileUpload` / `ImageColumn` / `ImageEntry` backed by `Storage::disk()` |
| 5.4 | **Dashboard Charts & Global Search** | `Chart` widgets (`bar`, `line`, `pie`, `doughnut`, `radar`, `scatter`, `bubble`), `TableWidget`, and `GlobalSearch` across both PHP resources and dynamic records |

---

## Phase 6: Governance, Eject to Code & Release

| # | Item | Scope |
| --- | --- | --- |
| 6.1 | **Governance & Security** | `tenant_id` multi-tenancy isolation, field-level RBAC in schemas, and automatic `dynamic_record_revisions` audit trail |
| 6.2 | **Eject to Code (`polypanel:eject`)** | CLI command that converts any mature dynamic schema into a real Laravel Migration + Eloquent Model + `Resource` class and migrates its data |
| 6.3 | **Imports, Exports & Notifications** | Queued CSV import/export, database notifications, and SSE broadcast notifications |
| 6.4 | **CI & Packagist Release** | PHPUnit job in `.github/workflows/ci.yml`, subtree split to `polypanel/laravel-php` in `.github/workflows/split.yml`, and Packagist release |
