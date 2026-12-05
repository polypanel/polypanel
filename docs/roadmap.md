# Roadmap

What Tram still needs to match Filament, in four phases. Each phase builds on the one before it.
Each item ships the same way: its own commits, HTTP tests, a browser check, an example in the
demo, and documentation.

Size is relative between items, not a time estimate: **S** small, **M** medium, **L** large,
**XL** very large.

## Phase 1: everyday essentials

| # | Item | Scope | Size |
| --- | --- | --- | --- |
| 1 | File uploads | `FileUpload` (one or many files, images with previews, accepted types, maximum size, a storage disk, the old file removed when replaced), `ImageColumn`, `ImageEntry` | L |
| 2 | Stronger relationships | Selects that search on the server, with `preload`; `createOptionForm`; many-to-many through a pivot table (multiple select, attach and detach in relation managers); HasOne inside a form | L |
| 3 | Complete authentication | Registration, password reset by email, email verification | M |
| 4 | Editable columns | `ToggleColumn`, `SelectColumn`, `TextInputColumn`, with validation and policies | M |

## Phase 2: advanced forms and tables

| # | Item | Scope | Size |
| --- | --- | --- | --- |
| 5 | RichEditor and Builder | Formatted text editing, and content built from blocks | L |
| 6 | Wizard | Forms in steps, on create pages and in action modals | M |
| 7 | Advanced tables | Row grouping, filters with their own forms (such as a date range), active filter indicators, table state kept between visits, clickable rows, empty states with actions | M–L |
| 8 | Simple resources and more actions | One page with modal create and edit, a replicate action, keyboard shortcuts | M |
| 9 | Live fields in repeaters and modals | The rest of reactive fields | S–M |

## Phase 3: notifications, dashboard, and import

| # | Item | Scope | Size |
| --- | --- | --- | --- |
| 10 | Database notifications | A bell in the top bar, read state, actions in notifications | M |
| 11 | A stronger dashboard | Dashboard filters, polling, custom widgets from plugins (`registerWidget`) | M |
| 12 | Import action | CSV upload, column mapping, validation per row, a queued job, a result report (needs item 1) | L |
| 13 | Queued export | For large tables | S |

## Phase 4: the framework

| # | Item | Scope | Size |
| --- | --- | --- | --- |
| 14 | Multi-tenancy | A tenant in the URL, a tenant switcher, queries and policies scoped to the tenant | XL |
| 15 | Multi-factor authentication | TOTP with recovery codes | M |
| 16 | Several panels in one application | Test and document | S |
| 17 | Plugins, round two | `make:tram-plugin`, plugin routes and migrations, a theme API (CSS, fonts, colors) | M |
| 18 | Testing helpers | Helpers for testing your own resources | M |
| 19 | Publishing | crates.io and npm packages, a documentation site, versioning and a changelog, more languages | M |

## Done

Resources, forms with layouts and reactive fields, tables with filters, summaries, export, and
reordering, view pages and infolists, actions, policies and lifecycle hooks, soft deletes,
login and profile, dashboard widgets, global search, custom pages, Arabic and right-to-left
layouts, dark mode, relation managers, and plugins with render hooks and custom components.
