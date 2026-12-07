# Laravel / PHP Roadmap (`polypanel/laravel`)

Phased development plan to bring `polypanel/laravel` to full parity with the Rust crate and
`@polypanel/react`. Each phase ships with PHPUnit + Orchestra Testbench feature tests, examples in
`demo-laravel/`, and updated guides in `docs/php/`.

---

## Phase 1: Core & CRUD MVP ✅ (Done)

- `Panel`, `PanelRegistry`, `PolyPanel` facade, `PolyPanelServiceProvider`, `EnsurePanelAccess`
- `Resource` backed by Eloquent models with authorization hooks, lifecycle hooks inside
  `DB::transaction()`, and automatic `SoftDeletes` support
- Core `Form` fields (`TextInput`, `Textarea`, `Select`, `Toggle`, `Checkbox`, `DatePicker`,
  `DateTimePicker`, `TimePicker`, `Hidden`) and layouts (`Section`, `Grid`)
- Automatic Laravel validation rules (`unique()` ignoring current ID, password hashing, blank
  password preservation, `visibleWhen`)
- Core `Table` (`TextColumn`, `IconColumn`, inline `ToggleColumn` and `SelectColumn`,
  `SelectFilter`, `TernaryFilter`, `trashed` filter, search, sort, pagination, bulk delete)
- `Infolist` (`TextEntry`, `IconEntry`) with automatic form mirroring on `ViewRecord`
- Dashboard `Stat` widgets (`count`, `sum`, `avg`, `make`) with polling endpoint
- Localization and automatic RTL support (`en`, `ar`, etc.)
- Artisan commands (`polypanel:install`, `make:polypanel-resource`)
- Laravel 11 / 12 / 13 support, `demo-laravel/` app, and PHPUnit feature test suite

---

## Phase 2: Everyday Essentials (Actions, Relationships, Auth, Uploads)

| # | Item | Scope |
| --- | --- | --- |
| 2.1 | **Actions** | `Action`, `ActionGroup`, `Action::replicate()`, record/bulk/header actions, confirmation modals, action forms, slide-overs, key bindings (`POST /{resource}/actions/{scope}/{action}`) |
| 2.2 | **Relationships** | `Select::relationship()` (preload + remote search `/{resource}/options/{field}` + `createOptionForm`), dotted relation columns/entries (`category.name` via eager loading) |
| 2.3 | **Relation Managers** | `RelationManager` on Edit and View pages for `HasMany` (CRUD + associate/dissociate) and `BelongsToMany` (attach/detach) |
| 2.4 | **Built-in Auth & Profile** | `Panel::login()`, `registration()`, `passwordReset()`, `emailVerification()`, `EditProfile`, serving `PolyPanel/Login`, `Register`, `EditProfile`, etc. |
| 2.5 | **File Uploads** | `FileUpload`, `ImageColumn`, `ImageEntry`, `FileEntry` backed by `Storage::disk()` with session-verified paths (`POST /{resource}/upload`) |

---

## Phase 3: Advanced Forms, Reactive Fields & Infolists

| # | Item | Scope |
| --- | --- | --- |
| 3.1 | **More Fields** | `Radio`, `CheckboxList`, `TagsInput`, `KeyValue`, `ColorPicker`, `MarkdownEditor`, `RichEditor` (HTML sanitization), `Slider`, `ToggleButtons`, `CodeEditor`, `OneTimeCodeInput`, `Placeholder`, `MorphToSelect`, `TableSelect` |
| 3.2 | **Composite & Layout Components** | `Repeater` (`cloneable`, `itemLabel`, `table`), `Builder` (`Block`), `Fieldset`, `Tabs`, `Wizard` (`Step` with server-side step validation) |
| 3.3 | **Reactive Fields** | `live()`, `afterStateUpdated()`, `dependsOn()` via `POST /{resource}/form-state` |
| 3.4 | **Rich Infolists & Decorations** | `ColorEntry`, `KeyValueEntry`, `RepeatableEntry`, `CodeEntry`, `Callout`, `EmptyState`, `RelationTable` |

---

## Phase 4: Advanced Tables, Dashboard & Global Search

| # | Item | Scope |
| --- | --- | --- |
| 4.1 | **Advanced Columns & Filters** | `CheckboxColumn`, `ColorColumn`, `TextInputColumn`, `Summary` (`sum`, `avg`, `min`, `max`, `count`), `Group`, `reorderable()`, `DateFilter`, `Filter::form()`, `QueryBuilder` filter (`AND`/`OR`) |
| 4.2 | **Responsive Tables** | `TableLayout` (`Split`, `Stack`), `contentGrid()`, `deferLoading()`, `poll()`, `persistState()` |
| 4.3 | **Dashboard & Global Search** | `Chart` widgets (`bar`, `line`, `pie`, `doughnut`, `radar`, `polar_area`, `scatter`, `bubble`), `TableWidget`, `dashboardFilters()`, and `GlobalSearch` (`GET /{path}/search`) |

---

## Phase 5: Imports, Exports, Notifications & Structure

| # | Item | Scope |
| --- | --- | --- |
| 5.1 | **Exports & Imports** | `exportable()` CSV with formula-injection protection + queued exports (`queueExportsOver`); `Importer` with CSV column mapping, Laravel Queue jobs, and failed-rows download |
| 5.2 | **Database Notifications** | Notification bell, unread count, mark read/unread, action buttons, polling + SSE streaming |
| 5.3 | **Resource Structure & Custom Pages** | `Cluster`, `ParentResource` (nested resources), `RecordPage`, `RelationGroup`, and `CustomPage` |

---

## Phase 6: Multi-tenancy, MFA, Plugins & Publishing

| # | Item | Scope |
| --- | --- | --- |
| 6.1 | **Multi-tenancy** | `Tenancy` (URL tenant slug, tenant switcher, registration & profile pages, custom domains, billing hook) |
| 6.2 | **Multi-factor Auth (MFA)** | Authenticator app (TOTP + QR + recovery codes) and email verification codes |
| 6.3 | **Plugins & Testing Helpers** | `Plugin` contract (routes, migrations, themes, `RenderHook`, custom fields/columns/entries/widgets) and `ResourceTest` helper |
| 6.4 | **Generators, CI & Packagist** | `make:polypanel-resource --generate` (schema introspection via `Schema::getColumns()`), PHPUnit job in `.github/workflows/ci.yml`, subtree split to `polypanel/laravel` in `.github/workflows/split.yml`, and Packagist release |
