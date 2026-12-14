# PolyPanel for Laravel (PHP)

PolyPanel builds Filament-style admin panels for **Laravel (11, 12, and 13)**: you define panels,
resources, forms, tables, infolists, and widgets in PHP, and PolyPanel serves the pages through
[Inertia](https://inertiajs.com) rendered by [`@polypanel/react`](../../packages/polypanel-react).

## Guides

1. [Getting started](getting-started.md): install `polypanel/laravel` and `@polypanel/react`, run
   `polypanel:install`, and create your first resource.
2. [Panels & dashboard](panels.md): path, branding, layout, authentication, multiple panels,
   localization (including Arabic RTL), and `Stat` widgets.
3. [Resources](resources.md): Eloquent models, labels, authorization hooks, lifecycle hooks, and
   soft deletes.
4. [Forms](forms.md): fields, layouts, automatic Laravel validation, password handling, and
   conditional visibility.
5. [Tables](tables.md): columns, inline editable columns, filters, search, sorting, pagination, and
   bulk delete.
6. [View pages & infolists](infolists.md): read-only record pages and automatic form mirroring.
7. [Roadmap](roadmap.md): phased development plan for `polypanel/laravel`.

## Shared frontend

Because PolyPanel's PHP package speaks the same JSON contract as the Rust crate, it reuses the exact
same [`@polypanel/react`](../frontend.md) pages, theme, dark mode, and right-to-left layout.

## Demo application

See [`demo-laravel/`](../../demo-laravel) for a working Laravel 13 application with `Products` and
`Categories` resources, dashboard stat cards, and English/Arabic RTL switching.
