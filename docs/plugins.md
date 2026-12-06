# Plugins

A plugin packages part of a panel so another application can add it in one line: resources,
custom pages, widgets, navigation, translations, render hooks, routes, database tables, a theme,
and React components for custom fields, columns, and entries. A plugin has two halves:

- a Rust half, which implements `Plugin` and adds its parts to the panel;
- a React half, which registers the components its Rust half names.

The demo's `StoreToolsPlugin` (`demo/src/plugins/store_tools.rs` and
`demo/resources/js/plugins/store-tools.tsx`) is a complete example, with its own table and routes,
and `WorkspaceThemePlugin` (`demo/src/plugins/workspace_theme.rs`) is a theme.

## Making a plugin

```shell
cargo run -- make:polypanel-plugin Blog
```

writes `src/admin/blog.rs`, with a `BlogPlugin` that adds a top bar badge and a route, and its
React half, `resources/js/plugins/blog.tsx`; and adds `.plugin(blog::BlogPlugin::make())` to the
admin panel. Register the React half in `resources/js/app.tsx`, as the command says:

```tsx
import { registerPlugin } from '@polypanel/react';
import blog from './plugins/blog';

registerPlugin(blog);
```

To share it between applications, move both halves into a crate and an npm package of their
own: a plugin only uses PolyPanel's public API.

## The Rust half

```rust
use polypanel::prelude::*;

pub struct BlogPlugin {
    navigation_group: String,
}

impl BlogPlugin {
    pub fn make() -> Self {
        Self { navigation_group: "Blog".into() }
    }

    /// Options are plain builder methods.
    pub fn navigation_group(mut self, group: impl Into<String>) -> Self {
        self.navigation_group = group.into();
        self
    }
}

impl Plugin for BlogPlugin {
    fn id(&self) -> &str {
        "blog"
    }

    fn register(&self, panel: PanelBuilder) -> PanelBuilder {
        panel
            .resource(PostResource { group: self.navigation_group.clone() })
            .page(BlogSettingsPage)
            .render_hook(RenderHook::TopbarEnd, "blog-drafts-count")
            .translations("ar", [("Posts", "المقالات")])
    }
}
```

`register` receives the panel builder, so a plugin can call any of its methods. The application
adds the plugin like any other part of the panel:

```rust
Panel::make()
    .path("/admin")
    .plugin(BlogPlugin::make().navigation_group("Content"))
```

A panel takes each plugin id once; a second plugin with the same id panics at startup. Read a
plugin's options back anywhere you have the panel, such as in a handler that takes
[`CurrentPanel`](panels.md#several-panels):

```rust
if let Some(blog) = panel.plugin::<BlogPlugin>() {
    // ...
}
let has_blog = panel.has_plugin("blog");
```

## Routes

`.routes(..)` serves routes under the panel's path, behind its login, email verification,
`can_access`, multi-factor authentication, and tenant, like PolyPanel's own pages. `.public_routes(..)`
serves routes anyone reaches, such as a webhook or a feed. Handlers take `CurrentPanel` to know
which panel the request is for:

```rust
fn register(&self, panel: PanelBuilder) -> PanelBuilder {
    panel
        .public_routes(|route| {
            route.get("/store-tools/status", status);        // GET /admin/store-tools/status
        })
        .routes(|route| {
            route.post("/store-tools/status", update_status);
        })
}

pub async fn update_status(panel: CurrentPanel, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = panel.viewer(&request).await?;
    // ...
}
```

An application can call `.routes(..)` on its own panel too. In the browser, `fetchJson(url,
{ method, body })` from `@polypanel/react` sends JSON with the CSRF token:

```tsx
const status = await fetchJson<{ open: boolean }>(`${panel.dashboardUrl}/store-tools/status`, {
    method: 'POST',
    body: { open: false },
});
```

## Migrations

A plugin with tables of its own keeps their migrations in its crate and answers them from
`migrations`. `migrate` runs them with the application's, once however many panels take the
plugin:

```rust
laravel::db::migrations!(fn migrations = "database/plugins/store_tools");

impl Plugin for StoreToolsPlugin {
    fn migrations(&self) -> Option<laravel::db::Migrations> {
        Some(migrations())
    }
    // ...
}
```

## Themes

A theme is a plugin that sets the panel's look with these builder methods, which an application
can also call on its panel:

| Method | What it does |
| --- | --- |
| `.primary_color("#0f766e")` | A palette name, such as `teal`, or any hex color, whose lighter and darker shades PolyPanel mixes |
| `.font("Cairo")` | A family from [Bunny Fonts](https://fonts.bunny.net), loaded in weights 400 to 700 |
| `.font_url("Brand Sans", "/fonts/brand.css")` | A font your own stylesheet loads |
| `.stylesheet("/css/brand.css")` | A stylesheet on every page of the panel, after PolyPanel's |
| `.css_variable("--radius-xl", "1rem")` | A CSS variable on every page, such as a Tailwind theme variable |

```rust
pub struct WorkspaceThemePlugin;

impl Plugin for WorkspaceThemePlugin {
    fn id(&self) -> &str {
        "workspace-theme"
    }

    fn register(&self, panel: PanelBuilder) -> PanelBuilder {
        panel
            .primary_color("#0f766e")
            .font("Cairo")
            .css_variable("--radius-xl", "1rem")
            .stylesheet("/css/workspace.css")
    }
}
```

The panel's pages, the login page included, get them as the `theme` prop. PolyPanel's components use
`--polypanel-primary-*` for the primary color and Tailwind's variables for the rest, so a stylesheet can
also change those, such as `--color-gray-50` for the page background.

## Custom fields, columns, and entries

`CustomField`, `CustomColumn`, and `CustomEntry` name a React component instead of using a
built-in one. `.prop(key, value)` passes settings to it:

```rust
CustomField::make("rating", "star-rating")
    .prop("max", 5)
    .required()
    .min_value(1.0)
    .max_value(5.0)

CustomColumn::make("rating", "star-rating").prop("max", 5).sortable()

CustomEntry::make("rating", "star-rating").prop("max", 5)
```

A custom field works like a built-in one:

- **Validation:** `required`, `min_value`, `unique`, and the other rule modifiers apply.
  `.rule(..)` adds any other `laravel::validation::Rule`, and works on built-in fields too.
- **Saving:** the value is saved with its JSON type. Numbers stay numbers, and lists and objects
  are saved as JSON text.
- **Conditions and layouts:** visibility conditions and layouts work as usual.
- **View page:** on a page whose infolist mirrors the form, the field becomes a custom entry with
  the same component name and props.

A plugin crate can wrap these in its own builders, so applications don't repeat the component
name:

```rust
pub struct StarRating;

impl StarRating {
    pub fn make(name: impl Into<String>) -> Field {
        CustomField::make(name, "star-rating").prop("max", 5).min_value(1.0).max_value(5.0)
    }

    pub fn column(name: impl Into<String>) -> Column {
        CustomColumn::make(name, "star-rating").prop("max", 5)
    }
}
```

When no component is registered under a field's name, the form shows a notice in its place. An
unregistered column or entry falls back to plain text.

## Widgets

A plugin's `register` can add dashboard widgets like the application does. A
[`CustomWidget`](dashboard.md#custom-widgets) renders a component the React half registers under
`widgets`:

```rust
fn register(&self, panel: PanelBuilder) -> PanelBuilder {
    panel.widget(
        CustomWidget::make("publishing-goal")
            .heading("Publishing goal")
            .prop("goal", 10)
            .polling(15),
    )
}
```

The widget goes after the ones added before the plugin, so call `.plugin(..)` where it should
appear.

## Render hooks

A render hook shows a registered component at a place in the layout:

| Hook | Where |
| --- | --- |
| `SidebarNavStart`, `SidebarNavEnd` | Above and below the sidebar's navigation |
| `TopbarStart`, `TopbarEnd` | In the top bar, before the search box and before the menus |
| `ContentStart`, `ContentEnd` | Above the page heading and below the page content |
| `Footer` | At the bottom of every page |
| `LoginFormBefore`, `LoginFormAfter` | Above and below the login form |

```rust
panel
    .render_hook(RenderHook::TopbarEnd, "store-status")
    .render_hook(
        RenderHook::ContentStart,
        HookComponent::make("announcement")
            .prop("message", "Free shipping this week.")
            .only_on(["dashboard", "products"]),
    )
```

`only_on` takes resource or custom page slugs, `dashboard`, or `login`. Applications use render
hooks directly too: a plugin isn't required.

## The React half

Write the components and declare them with `definePlugin`:

```tsx
import { type CustomFieldProps, type CustomColumnProps, type HookComponentProps, definePlugin, useT } from '@polypanel/react';

function StarRatingField({ value, onChange, props, id, labelId, describedBy, disabled }: CustomFieldProps) {
    // `id` goes on the control the label points to; `labelId` labels a group of controls.
    // ...
}

function StarRatingColumn({ value, props }: CustomColumnProps) {
    // ...
}

function StoreStatus({ panel, props }: HookComponentProps) {
    const t = useT();
    return <span>{t('Store open')}</span>;
}

export default definePlugin({
    id: 'store-tools',
    fields: { 'star-rating': StarRatingField },
    columns: { 'star-rating': StarRatingColumn },
    entries: { 'star-rating': StarRatingEntry },
    components: { 'store-status': StoreStatus },
    widgets: { 'publishing-goal': PublishingGoal },
});
```

Then register it once in the application's `resources/js/app.tsx`, before `createInertiaApp`:

```tsx
import { registerPlugin } from '@polypanel/react';
import storeTools from './plugins/store-tools';

registerPlugin(storeTools);
```

What each component receives:

- **Field** (`CustomFieldProps`):
  - `field`, `value`, and `onChange(value)`;
  - the Rust `props`;
  - `id`, `labelId`, and `describedBy` for accessibility;
  - `error` and `disabled`.
- **Column** (`CustomColumnProps`): `column`, the row's `value`, and `props`.
- **Entry** (`CustomEntryProps`): `field`, `value`, the whole `record`, and `props`.
- **Hook component** (`HookComponentProps`): the panel's props (`panel`) and the hook's `props`.
  On the login page, `panel` has only the brand name, primary color, and hooks.
- **Widget** (`CustomWidgetProps`): the widget's `heading`, its `props` (with what `data` loaded),
  and the dashboard's `filters`.

`registerField`, `registerColumn`, `registerEntry`, `registerComponent`, and `registerWidget` register one
component at a time, for an application's own components outside a plugin. Components can use
`useT` for translations, so a plugin's Rust half can ship its strings with `.translations`.
