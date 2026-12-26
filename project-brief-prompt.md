# Project brief: PolyPanel, admin panels for several languages

You are helping me, the maintainer of an open-source project, make decisions about it. Read this
brief first: it explains what the project is, who it is for, where it stands, and where it is
going. Then do the task at the end. Answer in Arabic, but keep code, package names, and
technical terms in English.

## What it is

**PolyPanel** is an open-source framework for building admin panels, inspired by Filament (the
popular admin panel for Laravel in PHP). It starts in Rust, as the crate `polypanel` and the npm
package `@polypanel/react`, and is planned for Go and PHP too, with Vue beside React. Nothing has
been published yet.

It runs on top of **Laravel for Rust**, a Rust port of Laravel's ideas (routing, query builder,
validation, sessions, queues, mail, Inertia). Filament itself can't run there, because Filament
is built on Livewire and Blade, which are PHP-only. This project keeps Filament's developer
experience and moves the rendering to React through Inertia.

| | Filament (PHP) | PolyPanel (Rust) |
| --- | --- | --- |
| Resource definition | PHP classes | Rust `impl Resource` |
| Rendering | Livewire + Blade | Inertia + React + Tailwind |
| Validation | Laravel rules | Rules built from the form's fields |
| Database access | Eloquent | Laravel for Rust's query builder |

## How it feels to use

The developer describes a resource's form and table in Rust with a fluent, chainable API, and the
framework serves complete list, create, edit, and view pages:

```rust
impl Resource for ProductResource {
    fn model_table(&self) -> &str { "products" }

    fn form(&self, form: Form) -> Form {
        form.columns(2).schema([
            TextInput::make("name").required().max_length(255),
            TextInput::make("price").numeric().required().prefix("$"),
            Select::make("status").options([("draft", "Draft"), ("published", "Published")]),
            Toggle::make("is_featured").label("Featured"),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("name").searchable().sortable(),
                TextColumn::make("price").money("USD").sortable(),
                IconColumn::make("is_featured").boolean(),
            ])
            .filters([TernaryFilter::make("is_featured")])
    }
}
```

## Who it is for

- Rust developers building business applications, back offices, SaaS dashboards, and internal
  tools, who want an admin panel without writing a frontend by hand.
- Laravel and Filament developers moving to Rust for performance, safety, or a single binary,
  who want the workflow they already know.
- Teams that need Arabic and other right-to-left languages done properly. Many admin panels
  treat RTL as an afterthought.

## What already works (version 0.1, five development phases done, all tested)

- **Panels:** several panels in one app, branding, logos, colors, a collapsible sidebar or top
  navigation, dark mode, global search, and custom pages.
- **Resources:** list, create, edit, and view pages; relation managers; nested resources;
  clusters; soft deletes; policies per record; and lifecycle hooks.
- **Forms:** dozens of fields with validation and reactive state, wizards, repeaters, block
  builders, a rich text editor, a code editor, file uploads, and input masks.
- **Tables:** search, sorting, filters including a query builder, grouping, summaries, editable
  columns, responsive card layouts, polling, CSV export and queued import.
- **Actions:** modals, slide-overs, action groups, bulk actions, and keyboard shortcuts.
- **Dashboards:** stats and line, bar, pie, radar, scatter, and bubble charts, plus table widgets.
- **Accounts:** login, registration, password reset, email verification, two-factor codes from
  an app or by email, and multi-tenancy with tenant registration, custom domains, and a billing
  hook.
- **Notifications:** a database notification bell, pushed live to open pages.
- **Languages:** English, Arabic, French, and Spanish built in. Arabic gets full right-to-left
  layouts, charts included.
- **Ecosystem:** plugins with their own routes, migrations, and themes; generators
  (`make:` commands); testing helpers; and a documentation site built with Astro.

## Strategy

1. **Ship 0.1.0 soon.** Publish the Rust crate on crates.io and the React package on npm, and put
   the documentation site on GitHub Pages. The code is ready.
2. **One frontend, many backends.** The React pages read only JSON sent through Inertia, so any
   server that sends the same JSON gets the same panels. The plan, in order: write that JSON up as
   a versioned protocol with shared test cases; move the code that isn't React into
   `@polypanel/core` and the styles into `@polypanel/theme`; add a Go backend (no Filament exists
   for Go); add `@polypanel/vue` (Laravel developers often prefer Vue); then a PHP backend for
   Laravel, where Filament dominates and PolyPanel offers React or Vue, first-class RTL, and the
   same API across three languages.
3. **Keep each backend thin.** Every feature risks being written once per backend and frontend.
   Logic belongs in the protocol and `@polypanel/core` wherever possible.
4. **Win on developer experience.** Every API should feel familiar to a Filament developer and
   natural in each language.
5. **Arabic and RTL as a real differentiator.** First-class RTL is rare in admin panels.
6. **Phase 6, ideas from MoonShine:** quick filter tabs, list metrics, card views, bulk edit,
   settings pages, roles and permissions, social login, a JSON API, resources backed by any data
   source, more UI components, and background handlers with progress.
7. **Grow an ecosystem** of plugins, themes, and starter kits, under the MIT license. Anything
   commercial is undecided.

## Where things live

One development repository, `polypanel/polypanel`, holds every language. Each package is copied
to a read-only repository for installing: `polypanel/laravel-rust`, `polypanel/react`, and later
`polypanel/vue`, `polypanel/go` (the Go module path), and `polypanel/laravel-php` (Packagist).

## Constraints

- The name `polypanel` is free on crates.io, npm (`@polypanel/react`), Packagist, and the Go
  proxy. A developer browser called Polypane exists; the names differ by one letter.
- In code it reads `cargo add polypanel`, `use polypanel::prelude::*`, `npm i @polypanel/react`,
  and commands like `polypanel:install` and `make:polypanel-plugin`.

## The task

[Replace this section with what you need. For example:]

Write a launch plan for PolyPanel 0.1.0: the announcement post, where to share it (Rust, Laravel,
and Arabic developer communities), and what to show in a 60-second demo video.
