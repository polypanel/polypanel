# Plugins

A plugin packages part of a panel so another application can add it in one line: resources,
custom pages, widgets, navigation, translations, render hooks, and React components for custom
fields, columns, and entries. A plugin has two halves:

- a Rust half, which implements `Plugin` and adds its parts to the panel;
- a React half, which registers the components its Rust half names.

The demo's `StoreToolsPlugin` (`demo/src/plugins/store_tools.rs` and
`demo/resources/js/plugins/store-tools.tsx`) is a complete example.

## The Rust half

```rust
use tram::prelude::*;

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
import { type CustomFieldProps, type CustomColumnProps, type HookComponentProps, definePlugin, useT } from '@tramrs/react';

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
import { registerPlugin } from '@tramrs/react';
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
