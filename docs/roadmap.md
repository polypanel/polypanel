# Roadmap

What Tram still needs to match Filament, in phases, each building on the one before it. Phases 1
to 4 are done; phase 5 lists what a comparison with Filament's own components and panel settings
found still missing. Each item ships the same way: its own commits, HTTP tests, a browser check in
English and right-to-left Arabic, an example in the demo, and documentation.

Size is relative between items, not a time estimate: **S** small, **M** medium, **L** large.

## Phase 1: everyday essentials

Done: complete authentication (item 3) and editable columns (item 4).

## Phase 2: advanced forms and tables

Done: RichEditor and Builder (item 5), wizards (item 6), advanced tables (item 7), simple
resources with more actions (item 8), and live fields and uploads in repeaters and modals (item 9).

## Phase 3: notifications, dashboard, and import

Done: database notifications (item 10), a stronger dashboard (item 11), CSV imports (item 12), and
queued exports for large tables (item 13).

## Phase 4: the framework

Done:

- several panels in one application (item 16);
- multi-tenancy (item 14);
- multi-factor authentication with an authenticator app and recovery codes (item 15);
- plugins with their own routes, migrations, and themes, made with `make:tram-plugin` (item 17);
- helpers for testing your own resources (item 18);
- ready to publish (item 19): package metadata for crates.io and npm, a changelog and a release
  checklist, a documentation site built with mdBook, and French and Spanish beside Arabic. The
  first release to crates.io and npm waits for the maintainers; see [Releasing](releasing.md).

## Phase 5: closing the gap with Filament

The same items, with acceptance criteria for each, are a GitSynk plan at
`.onsynk/gitsynk/plans/phase-5.text`, and each is a GitHub issue.

| # | Item | Scope | Size | Issue |
| --- | --- | --- | --- | --- |
| 20 | Panel chrome | Brand logo (with a dark mode logo), favicon, a sidebar that collapses on desktop, top navigation instead of the sidebar, user menu items, and navigation badges | M | [#4](https://github.com/tramrs/tramrs/issues/4) |
| 21 | Safer saving | Unsaved changes alerts, saving in a database transaction, passwords that can be revealed, and verifying a changed email address | M | [#5](https://github.com/tramrs/tramrs/issues/5) |
| 22 | Resource structure | Clusters, sub-navigation between a record's pages, nested resources, pages that manage related records, and relation manager groups | L | [#6](https://github.com/tramrs/tramrs/issues/6) |
| 23 | Associate and dissociate | Associate and dissociate actions for has-many relation managers, one record or in bulk | S | [#7](https://github.com/tramrs/tramrs/issues/7) |
| 24 | Action presentation | Action groups (a dropdown of row actions), slide-overs, modal widths, link and icon button actions, and select actions | M | [#8](https://github.com/tramrs/tramrs/issues/8) |
| 25 | More fields | Slider, ToggleButtons, CodeEditor, OneTimeCodeInput, MorphToSelect, and TableSelect | L | [#9](https://github.com/tramrs/tramrs/issues/9) |
| 26 | Field options | Hints, prefix and suffix icons, read-only fields, autofocus, input masks, autocomplete, and repeaters that clone items, label them, and show as a table | M | [#10](https://github.com/tramrs/tramrs/issues/10) |
| 27 | More columns | ColorColumn, CheckboxColumn, column groups, tooltips, alignment, and relative times | M | [#11](https://github.com/tramrs/tramrs/issues/11) |
| 28 | Advanced filtering | A query builder filter with text, number, date, boolean, select, and relationship constraints; multi-select filters; and searching one column at a time | L | [#12](https://github.com/tramrs/tramrs/issues/12) |
| 29 | Responsive tables | Split, stack, and grid layouts on small screens, deferred loading, and polling | M | [#13](https://github.com/tramrs/tramrs/issues/13) |
| 30 | Layout and infolist components | CodeEntry, Callout, Flex, EmptyState, Html, Text, and Image components, tables embedded in view pages, and the open tab kept in the URL | M | [#14](https://github.com/tramrs/tramrs/issues/14) |
| 31 | More charts | Radar, scatter, bubble, and polar area charts | S | [#15](https://github.com/tramrs/tramrs/issues/15) |
| 32 | Tenant pages and email codes | Tenant profile and registration pages, tenants found by domain, a billing hook, and multi-factor codes sent by email | L | [#16](https://github.com/tramrs/tramrs/issues/16) |
| 33 | Broadcast notifications | Notifications pushed to the browser as they are sent, without polling | M | [#17](https://github.com/tramrs/tramrs/issues/17) |

Not planned: Filament's plugins for Spatie's PHP packages (media library, settings, tags), which
belong to the PHP ecosystem, and SPA mode, which Inertia already gives every panel.

## Done

Resources, forms with layouts and reactive fields (live fields and uploads work inside repeaters, blocks, and modals too), a rich text editor and block builders, wizards, tables with filters (including filters with their own forms and
active filter chips), grouping, clickable rows, empty states, saved state, editable columns,
summaries, export (queued for large tables), queued CSV imports, and reordering, view pages and infolists, simple resources managed in modals, actions (including
replicating a record and keyboard shortcuts), policies and lifecycle hooks, soft
deletes, database notifications under a bell, several panels in one application, multi-tenancy with a
tenant switcher, login and profile, registration, password reset by email, email verification, multi-factor
authentication, dashboard
widgets with filters, polling, and custom widgets, global search, custom pages, Arabic, French, and Spanish with right-to-left layouts for Arabic, dark mode, relation
managers, plugins with render hooks, custom components, routes, migrations, and themes, file uploads with image columns and
entries, and stronger relationships: selects that search on the server or preload, creating options
from a select, many-to-many selects and relation managers that attach and detach, and has one
layouts.
