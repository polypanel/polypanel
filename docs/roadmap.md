# Roadmap

What Tram still needs to match Filament, in four phases. Each phase builds on the one before it.
Each item ships the same way: its own commits, HTTP tests, a browser check, an example in the
demo, and documentation.

Size is relative between items, not a time estimate: **S** small, **M** medium, **L** large,
**XL** very large.

## Phase 1: everyday essentials

Done: complete authentication (item 3) and editable columns (item 4).

## Phase 2: advanced forms and tables

Done: RichEditor and Builder (item 5), wizards (item 6), advanced tables (item 7), simple
resources with more actions (item 8), and live fields and uploads in repeaters and modals (item 9).

## Phase 3: notifications, dashboard, and import

Done: database notifications (item 10), a stronger dashboard (item 11), CSV imports (item 12), and
queued exports for large tables (item 13).

## Phase 4: the framework

Done: several panels in one application (item 16), multi-tenancy (item 14), and multi-factor
authentication with an authenticator app and recovery codes (item 15), and plugins with their own
routes, migrations, and themes, made with `make:tram-plugin` (item 17).

| # | Item | Scope | Size |
| --- | --- | --- | --- |
| 18 | Testing helpers | Helpers for testing your own resources | M |
| 19 | Publishing | crates.io and npm packages, a documentation site, versioning and a changelog, more languages | M |

## Done

Resources, forms with layouts and reactive fields (live fields and uploads work inside repeaters, blocks, and modals too), a rich text editor and block builders, wizards, tables with filters (including filters with their own forms and
active filter chips), grouping, clickable rows, empty states, saved state, editable columns,
summaries, export (queued for large tables), queued CSV imports, and reordering, view pages and infolists, simple resources managed in modals, actions (including
replicating a record and keyboard shortcuts), policies and lifecycle hooks, soft
deletes, database notifications under a bell, several panels in one application, multi-tenancy with a
tenant switcher, login and profile, registration, password reset by email, email verification, multi-factor
authentication, dashboard
widgets with filters, polling, and custom widgets, global search, custom pages, Arabic and right-to-left layouts, dark mode, relation
managers, plugins with render hooks, custom components, routes, migrations, and themes, file uploads with image columns and
entries, and stronger relationships: selects that search on the server or preload, creating options
from a select, many-to-many selects and relation managers that attach and detach, and has one
layouts.
