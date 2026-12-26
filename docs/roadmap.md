# Roadmap

What PolyPanel still needs to match Filament, in phases, each building on the one before it. Phases 1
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
- plugins with their own routes, migrations, and themes, made with `make:polypanel-plugin` (item 17);
- helpers for testing your own resources (item 18);
- ready to publish (item 19): package metadata for crates.io and npm, a changelog and a release
  checklist, a documentation site built with mdBook, and French and Spanish beside Arabic. The
  first release to crates.io and npm waits for the maintainers; see [Releasing](releasing.md).

## Phase 5: closing the gap with Filament

Done:

- panel chrome (item 20, [#4](https://github.com/polypanel/polypanel/issues/4)): brand logos with a
  dark mode logo, favicons, a sidebar that folds to icons, top navigation, user menu items, and
  navigation badges;
- safer saving (item 21, [#5](https://github.com/polypanel/polypanel/issues/5)): database
  transactions around saves, deletes, and actions with their hooks, unsaved changes alerts,
  revealable passwords, and email changes confirmed from the new address;
- resource structure (item 22, [#6](https://github.com/polypanel/polypanel/issues/6)): clusters,
  sub-navigation between a record's pages, nested resources, pages that manage related records,
  and relation manager groups;
- associate and dissociate (item 23, [#7](https://github.com/polypanel/polypanel/issues/7)): has-many
  relation managers that associate existing records, offering only those with no owner, and
  dissociate one or several, with `can_associate` and `can_dissociate` policies;
- action presentation (item 24, [#8](https://github.com/polypanel/polypanel/issues/8)): action groups,
  button, link, and icon styles, slide-overs, modal widths, and select actions;
- more fields (item 25, [#9](https://github.com/polypanel/polypanel/issues/9)): sliders, toggle
  buttons, a code editor, one-time code inputs, morph-to selects that store a type and a key, and
  table selects that pick rows from a modal table;
- field options (item 26, [#10](https://github.com/polypanel/polypanel/issues/10)): hints, icons,
  read-only fields, autofocus, autocomplete, input masks, and repeaters that clone items, title
  them, and show as a table;
- more columns (item 27, [#11](https://github.com/polypanel/polypanel/issues/11)): color and
  checkbox columns, column groups, tooltips, alignment, and relative times;
- advanced filtering (item 28, [#12](https://github.com/polypanel/polypanel/issues/12)): a query builder
  filter with "and" rules in "or" groups, multi-select filters, and search boxes for single
  columns;
- responsive tables (item 29, [#13](https://github.com/polypanel/polypanel/issues/13)): rows as cards
  below a breakpoint or always, card grids, columns kept for wider screens, rows loaded after the
  page, and polling that keeps the selection;
- layout and infolist components (item 30, [#14](https://github.com/polypanel/polypanel/issues/14)):
  callouts, text, HTML, images, empty states, flex rows, code entries, relation tables inside
  infolists, and tabs kept in the URL;
- more charts (item 31, [#15](https://github.com/polypanel/polypanel/issues/15)): radar, polar area,
  scatter, and bubble charts, mirrored in right-to-left languages;
- tenant pages and email codes (item 32, [#16](https://github.com/polypanel/polypanel/issues/16)):
  pages to register a tenant and edit the current one, tenants on their own domains, a billing
  hook that can require a subscription, and multi-factor codes sent by email;
- broadcast notifications (item 33, [#17](https://github.com/polypanel/polypanel/issues/17)):
  notifications pushed to open pages over a server-sent event stream as they are saved, from
  requests and queued jobs alike, each user on their own stream, with polling when it's down.

The same items, with acceptance criteria for each, are a GitSynk plan at
`.onsynk/gitsynk/plans/phase-5.text`, and each is a GitHub issue. Every item of phase 5 is done.

Not planned: Filament's plugins for Spatie's PHP packages (media library, settings, tags), which
belong to the PHP ecosystem, and SPA mode, which Inertia already gives every panel.

## Phase 6: ideas from MoonShine

[MoonShine](https://getmoonshine.app) is another admin panel for Laravel. These items take what it
has and PolyPanel, after phase 5, still lacks; some (query tags, list metrics, roles, social login) close
gaps with Filament's plugins too. They are a GitSynk plan at `.onsynk/gitsynk/plans/phase-6.text`,
with acceptance criteria for each, and each is a GitHub issue.

| # | Item | Scope | Size | Priority | Issue |
| --- | --- | --- | --- | --- | --- |
| 34 | Query tags | Quick filter tabs above a list, with icons, counts, a default tag, the active one in the URL, and a dropdown when there are many | M | High | [#18](https://github.com/polypanel/polypanel/issues/18) |
| 35 | List metrics and partial refresh | Widgets above and below a resource's list that follow its filters, refreshed with the rows after an action | M | Medium | [#19](https://github.com/polypanel/polypanel/issues/19) |
| 36 | Card view | Records as cards with a title, subtitle, thumbnail, overlay, and actions, switchable with the table | M | Medium | [#20](https://github.com/polypanel/polypanel/issues/20) |
| 37 | Bulk edit | A built-in bulk action that changes chosen fields on every selected record, checking each record's policy | S | Medium | [#21](https://github.com/polypanel/polypanel/issues/21) |
| 38 | Settings pages | Pages whose form is saved to a settings table, read in code with `polypanel::settings::get` | M | Medium | [#22](https://github.com/polypanel/polypanel/issues/22) |
| 39 | Richer field conditions | Comparison operators, several conditions together, dates, and conditions that read a repeater's own row | S | Regular | [#23](https://github.com/polypanel/polypanel/issues/23) |
| 40 | Live validation | Fields checked against the server's rules when they lose focus, without saving | S | Regular | [#24](https://github.com/polypanel/polypanel/issues/24) |
| 41 | Roles and permissions | Roles, permissions per resource and ability, a Roles resource, and `can_*` defaults that check them | L | High | [#25](https://github.com/polypanel/polypanel/issues/25) |
| 42 | Social login | Signing in with GitHub, Google, or any OAuth 2 provider, and linking accounts on the profile | M | Regular | [#26](https://github.com/polypanel/polypanel/issues/26) |
| 43 | JSON API | Resources served as a JSON API with personal access tokens and an OpenAPI document | L | Regular | [#27](https://github.com/polypanel/polypanel/issues/27) |
| 44 | Any data source | Resources backed by an HTTP API, a file, or a list in memory instead of a table | L | Regular | [#32](https://github.com/polypanel/polypanel/issues/32) |
| 45 | Layout and menu blocks | A bottom bar on phones, a second bar for a page's menu, menu dividers, new-tab links, conditions, and color palettes | M | Regular | [#28](https://github.com/polypanel/polypanel/issues/28) |
| 46 | UI components | Alert, badge, card, carousel, popover, progress bar, rating, thumbnails, and dropdown for custom and view pages | M | Regular | [#29](https://github.com/polypanel/polypanel/issues/29) |
| 47 | More fields, round two | Slug, range, date range, rating, and position fields, with range filters | M | Regular | [#30](https://github.com/polypanel/polypanel/issues/30) |
| 48 | Handlers | Any background job as a resource button, with progress and a notification at the end; import and export move onto it | M | Regular | [#31](https://github.com/polypanel/polypanel/issues/31) |

Not planned: MoonShine's Blade, Alpine.js, and Livewire integration and its server-driven UI, which
Inertia and React already cover; its type casts, which serde covers; and its TinyMCE field, as PolyPanel
has its own rich text editor.

## Phase 7: more languages

PolyPanel's React pages read only the JSON its server sends through Inertia, so other servers can
serve the same panels. This phase turns that JSON into a contract and adds backends and a frontend.
Each item waits for the one before it.

| # | Item | Scope |
| --- | --- | --- |
| 49 | The protocol | The page props in `packages/polypanel-react/src/types.ts` written up as a versioned specification with a JSON Schema, and shared test cases that any server must pass |
| 50 | Shared frontend code | The code that isn't React (types, field conditions, wizards, keyboard shortcuts, formatting, the URL state) moved to `@polypanel/core`, and the styles to `@polypanel/theme` |
| 51 | Go | A Go module that serves panels over `net/http` with an Inertia adapter, passing the protocol's test cases |
| 52 | Vue | `@polypanel/vue`, the same pages for Vue 3 and `@inertiajs/vue3`, built on `@polypanel/core` |
| 53 | PHP | A Composer package for Laravel that serves panels with Inertia, for React or Vue |

Each language lives in this repository and is copied to its own read-only repository for
installing: `polypanel/go` for the Go module and `polypanel/laravel-php` for Packagist, beside
`polypanel/laravel-rust`, `polypanel/react`, and later `polypanel/vue`.

## Done

Resources, forms with layouts and reactive fields (live fields and uploads work inside repeaters, blocks, and modals too), a rich text editor and block builders, wizards, tables with filters (including filters with their own forms and
active filter chips), grouping, clickable rows, empty states, saved state, editable columns,
summaries, export (queued for large tables), queued CSV imports, and reordering, view pages and infolists, simple resources managed in modals, actions (including
replicating a record and keyboard shortcuts), policies and lifecycle hooks, soft
deletes, database notifications under a bell, several panels in one application, multi-tenancy with a
tenant switcher, login and profile, registration, password reset by email, email verification, multi-factor
authentication, dashboard
widgets with filters, polling, and custom widgets, global search, custom pages, Arabic, French, and Spanish with right-to-left layouts for Arabic, dark mode, relation
managers (grouped under one tab or on a page of their own), clusters, record sub-navigation,
nested resources, plugins with render hooks, custom components, routes, migrations, and themes, file uploads with image columns and
entries, and stronger relationships: selects that search on the server or preload, creating options
from a select, many-to-many selects and relation managers that attach and detach or associate and dissociate, and has one
layouts.
