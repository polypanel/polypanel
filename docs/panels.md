# Panels

A panel is the admin area: a path, a brand, a sidebar, and the resources, pages and widgets it
serves.

```rust
Panel::make()
    .path("/admin")
    .brand_name("Acme")
    .primary_color("indigo")
    .login::<User>()
    .resource(ProductResource)
    .page(ReportsPage)
    .widgets([Stat::count("Products", "products")])
    .build()
```

| Method | Default | |
| --- | --- | --- |
| `path` | `/admin` | Where the panel is served |
| `brand_name` | `Admin` | The name in the sidebar and page titles |
| `primary_color` | `amber` | `amber`, `orange`, `rose`, `emerald`, `teal`, `sky`, `blue`, `indigo`, or `violet` |
| `resource` | | Add a [resource](resources.md) |
| `page` | | Add a [custom page](custom-pages.md) |
| `widget`, `widgets` | | Add [dashboard widgets](dashboard.md) |

## Login and users

- `.login::<User>()` serves a login page at `/admin/login`, sends guests there and back to the
  page they asked for, and adds a user menu with a profile page and sign-out. The profile page
  edits the name, email and password.
- `.user::<User>()` tells the panel your user type without its own login page, for an application
  that signs users in elsewhere.
- `.authenticated()` only requires a signed-in user.
- `.user_table("admins", "id")` names the table the profile page saves to, when it isn't `users`.

Either way, resources see the user through [`Viewer`](resources.md#authorization).

## Navigation

Resources and custom pages appear in the sidebar, sorted by `navigation_sort` (then in the order you added them),
under their `navigation_group`. Add links to anywhere:

```rust
Panel::make()
    .navigation_item(
        NavigationItem::make("Storefront", "/")
            .icon("globe-alt")
            .group("Insights")
            .sort(10)
            .open_in_new_tab(),
    )
    .navigation_groups(["Shop", "Insights"])
```

`navigation_groups` sets the groups' order; groups it doesn't list come after, by name. Ungrouped items come first.

## Theme and dark mode

The top bar's theme menu switches between light, dark, and the system setting, and remembers the
choice in the browser. See [The React package](frontend.md#dark-mode) to avoid a flash of the
light theme when a page loads.

![Dark mode](screenshots/dark.png)

## Languages

Tram ships English and Arabic. Set the default language, the languages users can switch to, and
translations for your own labels:

```rust
Panel::make()
    .locale("en")
    .locales(["en", "ar"])
    .translations("ar", [("Products", "المنتجات"), ("Price", "السعر")])
```

With more than one language, the top bar has a language menu, which stores the choice in the
session. Tram translates its own interface, and looks up resource labels, field labels, column
labels, navigation groups, and notifications in the panel's translations. Translations can hold
`:name` placeholders.

Arabic, Hebrew, Persian and Urdu are laid out right to left. Tram sets `<html lang dir>`, and its
components use logical spacing, so the layout mirrors without any work on your part.

![Arabic](screenshots/rtl.png)
