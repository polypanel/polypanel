# Changelog

All notable changes to PolyPanel are recorded here. The `polypanel` crate and the `@polypanel/react` package
are released together, with the same version number, and follow
[Semantic Versioning](https://semver.org). Before 1.0, a minor version (0.2, 0.3) may break the
API; a patch version (0.1.1) never does.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

The first release, 0.1.0. Nothing has been published to crates.io or npm yet.

### Panels

- Panels with their own path, branding, colors, fonts, stylesheets, and CSS variables; several
  panels in one application, each with its own users, resources, and pages.
- Login, profile, registration, password reset by email, email verification, and email changes
  confirmed by a link sent to the new address; passwords that can be revealed.
- Multi-factor authentication with an authenticator app and recovery codes, optional or required
  per panel, and codes sent by email that expire, work once, and are rate-limited.
- Multi-tenancy: records split between teams, the team in the URL, a team switcher, and scoped
  queries; pages to register a team and edit the current one, teams on their own domains, and a
  billing hook that can require a subscription.
- Navigation groups, global search, dark mode, and keyboard shortcuts.
- Brand logos (with a dark mode logo) and favicons, a sidebar that folds to icons, navigation in
  the top bar, user menu items, and navigation badges.
- Languages: English, Arabic, French, and Spanish built in, right-to-left layouts, and the app's
  own translations.

### Resources, forms, and tables

- Resources with policies, lifecycle hooks, soft deletes, and simple resources managed in modals;
  saves, deletes, and actions in database transactions with their hooks, and alerts before
  unsaved changes are lost.
- Forms with layouts, validation, reactive and live fields, wizards, a rich text editor, block
  builders, repeaters (which can clone items, title them, and show as a table), file uploads, and
  relationship selects that search, preload, create options, and save many-to-many and has one
  relationships.
- Sliders, toggle buttons, a code editor, one-time code inputs, morph-to selects that store a type
  and a key, and table selects that pick rows from a searchable, paginated modal table.
- Field hints, prefix and suffix icons, read-only fields that are never saved, autofocus,
  autocomplete, and input masks checked on the server.
- A query builder filter with text, number, date, boolean, select, and relationship rules in "or"
  groups, bound as query parameters; select filters that take several options; and search boxes
  for single columns.
- Radar, polar area, scatter, and bubble charts, with point data for scatter and bubble charts;
  charts mirror in right-to-left languages, and averages leave out empty values.
- Callout, Text, Html (cleaned with ammonia), Image, and EmptyState components for forms and
  infolists, a Flex layout, `CodeEntry`, relation tables inside an infolist, and tabs that keep the
  open one in the URL (`persist_tab_in_query_string()`).
- Tables that show rows as cards on phones (`Split::from(Breakpoint::Md)`) or on every screen
  (`Stack::make()`), card grids, columns that wait for wider screens, rows loaded right after the
  page (`defer_loading()`), and polling (`poll(seconds)`) that keeps the selection.
- Color and checkbox columns, column groups under a shared heading, cell tooltips, column
  alignment, and dates shown as relative times in the panel's language.
- Tables with search, sorting, filters (including filters with their own forms and filter chips),
  grouping, summaries, editable columns, clickable rows, empty states, saved state, reordering,
  CSV export (queued for large tables), and CSV import with column mapping in a queued job.
- View pages and infolists, and relation managers that attach and detach, associate and
  dissociate, grouped under one tab or on a page of their own.
- Clusters of resources and pages with their own sub-navigation and URLs, sub-navigation between a
  record's pages, and nested resources served under a parent record, scoped to it and
  authorized by it.
- Record, bulk, and header actions with confirmation and modal forms, including replicate; action
  groups behind a menu button, button, link, and icon styles, slide-overs, modal widths, and
  select actions.

### Dashboard and notifications

- Stat, chart, and table widgets, dashboard filters, polling, and custom widgets.
- Database notifications under a bell, with read state and actions, polled or pushed to open
  pages over a server-sent event stream as they are saved.

### Extending PolyPanel

- Custom pages, render hooks, and custom fields, columns, and entries.
- Plugins with their own resources, pages, routes, migrations, and themes, made with
  `make:polypanel-plugin`.
- `polypanel::testing`: helpers to test your resources' lists, forms, and actions.

[Unreleased]: https://github.com/polypanel/polypanel/commits/main
