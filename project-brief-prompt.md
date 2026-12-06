# Project brief: an admin panel framework for Laravel for Rust

You are helping me, the maintainer of an open-source project, make decisions about it. Read this
brief first: it explains what the project is, who it is for, where it stands, and where it is
going. Then do the task at the end. Answer in Arabic, but keep code, package names, and
technical terms in English.

## What it is

An open-source framework for building admin panels in Rust, inspired by Filament (the popular
admin panel for Laravel in PHP). It is currently called **Tram**, published as the crate `tramrs`
and the npm package `@tramrs/react`. The name is not final: nothing has been published yet, and I
am open to a new name.

It runs on top of **Laravel for Rust**, a Rust port of Laravel's ideas (routing, query builder,
validation, sessions, queues, mail, Inertia). Filament itself can't run there, because Filament
is built on Livewire and Blade, which are PHP-only. This project keeps Filament's developer
experience and moves the rendering to React through Inertia.

| | Filament (PHP) | This project (Rust) |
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
   the documentation site on GitHub Pages. The code is ready; the open decision is the name.
2. **Win on developer experience.** Being "Filament for Rust" is the hook. Every API should feel
   familiar to a Filament developer and natural to a Rust developer.
3. **Arabic and RTL as a real differentiator.** First-class RTL is rare in admin panels. It is a
   strong reason to choose this project in the Arabic-speaking world, and a mark of quality
   elsewhere.
4. **Next phase (phase 6), ideas from MoonShine, another Laravel admin panel:** quick filter tabs,
   list metrics, card views, bulk edit, settings pages, roles and permissions, social login, a JSON
   API with OpenAPI, resources backed by any data source, more UI components, and background
   handlers with progress.
5. **Grow an ecosystem.** Third-party plugins, themes, and starter kits, the way Filament's
   ecosystem made it popular.
6. **Open source under MIT.** Adoption first; anything commercial (premium plugins, themes,
   hosting) can come later and is not decided.

## Constraints

- Nothing has been published yet, so renaming now costs nothing for users.
- The name must be free as a crate on crates.io, and free as an npm organization (for packages
  like `@name/react`) and a GitHub organization. If the plain name is taken there, a suffix like
  `-rs` or `hq` is acceptable for the organization only. Common English words are almost all taken
  on crates.io. These names were found free on crates.io: cupola, pavilion, belvedere, boardroom,
  dashwright, panelo, trampanel, tramdesk, trambase.
- The name appears in code: `cargo add name`, `use name::prelude::*`, `npm i @name/react`, and
  commands like `name:install` and `make:name-plugin`. It should be short, easy to type, and easy
  to say in both Arabic and English.

## The task

[Replace this section with what you need. For example:]

Suggest 10 names for this project that are not tied to the word "Tram" or to the Rust language.
For each name give: its meaning, how it fits an admin panel framework, how it reads in code
(`cargo add …`, `@…/react`), how it sounds in Arabic, and a logo idea. Then rank your top 3 and
explain why. Remind me to check that each name is free on crates.io, npm, and GitHub before
deciding.
