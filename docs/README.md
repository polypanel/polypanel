# PolyPanel documentation

PolyPanel builds Filament-style admin panels for [Laravel for Rust](https://github.com/laravel/rust): you
describe resources, forms, and tables in Rust, and PolyPanel serves the pages through Inertia with React
components.

1. [Getting started](getting-started.md): install PolyPanel, run `polypanel:install`, and generate your first
   resource.
2. [Panels](panels.md): path, branding, login and multi-factor authentication, navigation, theme,
   languages, and several panels in one application.
    - [Multi-tenancy](tenancy.md): records split between teams, with the team in the URL and a
      team switcher.
3. [Resources](resources.md): labels, relationships, relation managers, authorization,
   lifecycle hooks, soft deletes, and global search.
4. [Forms](forms.md): fields, validation, reactive fields, and layouts.
5. [Tables](tables.md): columns, filters, summaries, export (queued for large tables), and
   reordering.
    - [Importing records](imports.md): CSV files matched to columns, validated row by row in a
      queued job.
6. [View pages and infolists](infolists.md): read-only record pages.
7. [Actions](actions.md): record, bulk, and header actions with confirmation and modal forms.
8. [Notifications](notifications.md): database notifications under a bell, with read state and
   actions.
9. [Dashboard](dashboard.md): stats, charts, and table widgets.
10. [Custom pages](custom-pages.md): your own React pages inside the panel.
11. [Plugins](plugins.md): package resources, pages, render hooks, routes, migrations, themes,
    and custom fields, columns, and entries for other panels.
12. [The React package](frontend.md): page files, theme, dark mode, and translations in your own
    components.
13. [Testing](testing.md): test your resources' lists, forms, and actions with `polypanel::testing`.
14. [Releasing](releasing.md): versions, the changelog, the documentation site, and publishing to
    crates.io and npm.
15. [Roadmap](roadmap.md): what PolyPanel still needs to match Filament, in phase 5.
16. [Master Plan](PLAN.md): two-stage architecture plan (Stage 1: Foundation & Compile Engine; Stage 2: Visual Module Builder → AI Integration).
17. [Canonical JSON Protocol](protocol.md): versioned schema specification shared across Laravel PHP, Laravel Rust, Laravel Go, and React/Vue.
18. [Schema Engine](engine.md): `SchemaEngine`, compiled schemas (`polypanel:compile`), and AI/builder schema registration.
19. [Laravel / PHP documentation](php/README.md): separate guides for `polypanel/laravel`.

Colors used by badges, stats, charts and actions are one of `primary`, `success`, `warning`,
`danger`, `info`, and `gray`. Icons are [Heroicons](https://heroicons.com) names, such as
`shopping-bag` or `users`.
