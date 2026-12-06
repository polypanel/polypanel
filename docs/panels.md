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
| `id` | `admin` | Tells [several panels](#several-panels) apart |
| `path` | `/admin` | Where the panel is served |
| `brand_name` | `Admin` | The name in the sidebar and page titles |
| `brand_logo` | none | An image shown instead of the brand name; see [Branding](#branding) |
| `primary_color` | `amber` | `amber`, `orange`, `rose`, `emerald`, `teal`, `sky`, `blue`, `indigo`, `violet`, or a hex color such as `#0f766e` |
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
- `.user_table("admins", "id")` names the table the profile page, registration, and email
  verification use, when it isn't `users`.

Either way, resources see the user through [`Viewer`](resources.md#authorization).

`.can_access(|viewer| ..)` decides which logged-in users may use the panel. Others get a `403`,
and its login page refuses them with "These credentials do not match our records.":

```rust
.can_access(|viewer| viewer.user::<User>().is_some_and(|user| user.is_staff))
```

### Registration, password reset, and email verification

With `.login::<User>()`, turn on the rest of the account pages:

```rust
Panel::make()
    .login::<User>()
    .registration()
    .password_reset()
    .email_verification()
```

- `.registration()` serves a sign-up page at `/admin/register`, linked from the login page. It
  asks for a name, an email address that isn't taken, and a password of at least 8 characters,
  typed twice. It saves the user in the users table, with `created_at` and `updated_at` when the
  table has them, and signs them in.
- `.password_reset()` adds a "Forgot your password?" link to the login page. The page it opens
  emails a link to `/admin/reset-password/{token}`, where the user chooses a new password and is
  sent back to sign in. A link works once, for 60 minutes; asking again within a minute sends
  nothing; and the answer is the same whether or not the address has an account. Resetting a
  password signs the user out everywhere else.
- `.email_verification()` keeps users whose `email_verified_at` is empty on a page at
  `/admin/email-verification/prompt` until they open the link emailed to them. New users get the
  link when they register, and the page sends another. A link is signed, works for 60 minutes, and
  only for the signed-in user at the address it was sent to. JSON requests from unverified users
  get a 403.

The emails are Laravel's own [`ResetPasswordEmail` and `VerificationEmail`](https://github.com/laravel/rust-framework/blob/0.x/docs/authentication.md),
queued to the mailer `MAIL_MAILER` names, so run a queue worker, or set `QUEUE_CONNECTION=sync`.
Reset tokens live in the cache's default store, which every server must share. PolyPanel checks
verification itself, so the user type doesn't need to derive `MustVerifyEmail`. If it does, mark
your own pages as Laravel asks; PolyPanel's pages work beside them.

### Changing an email address

On the profile page, a user can type a new email address. With `.email_change_verification()`,
PolyPanel keeps the old one until the user opens a link it emails to the new one, so nobody can move an
account to an address they don't own:

```rust
Panel::make()
    .login::<User>()
    .email_change_verification()
```

The link is signed, works for 60 minutes, only for the signed-in user, and only while the account
still has the address it was sent from; if someone else takes the new address meanwhile, the
change is refused. Opening it changes the address, and, with `.email_verification()`, marks it
verified. The email is `polypanel::EmailChangeEmail`, with the link in its `url`. Only one panel of an
application can turn it on, as with `.email_verification()`.

Your resources' policies still decide what each user may do once they are in. The demo lets
anyone register, and only staff, with an `@example.com` address, add categories.

### Multi-factor authentication

`.multi_factor_authentication()` lets users protect their account with an authenticator app,
such as Google Authenticator, 1Password, or Authy (TOTP: six-digit codes that change every 30
seconds). It needs two columns on the users table; `polypanel:mfa-table` writes the migration:

```shell
cargo run -- polypanel:mfa-table
cargo run -- migrate
```

```rust
Panel::make()
    .login::<User>()
    .multi_factor_authentication()
```

- **Setting it up.** The profile page gets an "Authenticator app" section with a QR code and the
  key to type by hand. Once the user enters a code from the app, PolyPanel saves the secret and shows
  eight recovery codes, once. Each recovery code signs in one time when the phone is lost.
- **Logging in.** A user with an app gives their password, then a code from the app or a
  recovery code at `/admin/login/challenge`. Until they do, every panel sends them back to the
  challenge (JSON requests get a `401`); signing out still works. "Remember me" sets its cookie
  only once the code is right.
- **Managing it.** With a code, the profile page makes new recovery codes or turns the app off.
- **Safety.** The secret and the recovery codes' hashes are encrypted with `APP_KEY`. A code from
  the app works once, and the challenge allows five tries a minute, counted in the cache.

`.require_multi_factor_authentication()` also sends users without an app to their profile page
to set one up before they use the panel, and keeps them from turning it off. The demo's support
panel requires it.

#### Codes by email

`.email_authentication()` lets users get a code by email instead, or as well. It needs a mailer
and the `has_email_authentication` column, which `polypanel:mfa-table` adds too.

```rust
Panel::make()
    .login::<User>()
    .multi_factor_authentication()
    .email_authentication()
```

- **Turning it on.** The profile page gets an "Email codes" section: the user sends themselves a
  code and types it to turn email codes on, and the same to turn them off.
- **Logging in.** A user with email codes only gets a code by email right after their password.
  A user with an app as well uses the app, and can ask for an email from the challenge page.
- **Safety.** A code has six digits, works once, and expires after ten minutes. A new code
  replaces the last one. PolyPanel keeps only its hash, in the cache, and sends a user at most three
  codes every ten minutes; the challenge's limit of five tries a minute applies too.

In tests, fake the mailer and read the code from the `polypanel::mfa::EmailCodeEmail` it queued.

Because the user is logged in while the challenge waits, routes of your own outside PolyPanel's
panels should check `polypanel::mfa::awaiting_code(&request)` before trusting the login. In tests,
`polypanel::mfa::current_code(&secret)` gives the code an app would show.

## Saving safely

```rust
Panel::make()
    .database_transactions()
    .unsaved_changes_alerts()
```

- `.database_transactions()` runs each create, save, delete, restore, force delete, replicate, and
  action in a database transaction, with its lifecycle hooks. When an `after_save` hook fails, the
  save is undone, and the error shows on the form like a validation error. A resource can opt in
  or out on its own with [`database_transactions`](resources.md#lifecycle-hooks). Files a save
  stops using are only deleted once the save is kept.
- `.unsaved_changes_alerts()` asks before the user leaves a create or edit page, or their profile,
  with changes they haven't saved: following a link in the panel asks in a dialog, and closing or
  reloading the tab asks with the browser's own prompt. Saving, and forms in modals, don't ask.

Login and profile passwords have a button that shows what was typed; for your own password
fields, see [`revealable`](forms.md#validation).

## Database notifications

`.database_notifications()` puts a bell in the top bar, with the signed-in user's
[notifications](notifications.md).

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

A resource or custom page can show a badge next to its link, such as the number of records
waiting for review; see [Navigation badges](resources.md#navigation-badges).

`.cluster(Cluster::make("catalog"))` gathers resources and pages under one navigation item, with a
sub-navigation of their own and URLs under `/admin/catalog`; see [Clusters](resources.md#clusters).
A record's pages can have their own sub-navigation too; see
[Record sub-navigation](resources.md#record-sub-navigation).

### Folding the sidebar, or navigation on top

`.sidebar_collapsible_on_desktop()` adds a button at the bottom of the sidebar that folds it down
to its icons on wide screens; each icon keeps its label as a tooltip, and a badge becomes a dot.
The browser remembers the choice, per panel.

`.top_navigation()` puts the navigation in the top bar instead: the dashboard and ungrouped links
side by side, and each group as a menu. Small screens keep the menu button and the sliding
sidebar either way.

### The user menu

The menu under the user's name holds the profile and signing out. Add your own links between
them:

```rust
Panel::make()
    .user_menu_item(UserMenuItem::make("Reports", "reports").icon("chart-bar"))
    .user_menu_item(
        UserMenuItem::make("Documentation", "https://example.com/docs")
            .icon("document-text")
            .open_in_new_tab()
            .sort(10)
            .visible(|viewer| viewer.email().is_some_and(|email| email.ends_with("@acme.com"))),
    )
```

A URL without a leading `/` or a scheme, such as `reports`, is a page of the panel:
`/admin/reports`, under the tenant in a [tenant panel](tenancy.md). Items show in order of
`sort`, then in the order they were added.

## Branding

```rust
Panel::make()
    .brand_name("Acme")
    .brand_logo("/images/logo.svg")
    .dark_mode_brand_logo("/images/logo-dark.svg")
    .brand_logo_height("2.5rem")
    .favicon("/favicon.svg")
```

| Method | Default | |
| --- | --- | --- |
| `brand_name` | `Admin` | The page titles, and the sidebar when there's no logo |
| `brand_logo` | none | An image in the sidebar, the top bar, and the pages guests see; its alt text is the brand name |
| `dark_mode_brand_logo` | `brand_logo` | The logo in dark mode |
| `brand_logo_height` | `2rem` | Any CSS length |
| `favicon` | none | The tab's icon, on every page of the panel and its login; a folded sidebar shows it in place of a wide logo |

Without a logo, the panel shows its name next to its first letter.

## Theme and dark mode

The top bar's theme menu switches between light, dark, and the system setting, and remembers the
choice in the browser. See [The React package](frontend.md#dark-mode) to avoid a flash of the
light theme when a page loads.

![Dark mode](screenshots/dark.png)

The font, extra stylesheets, and CSS variables are set with `.font(..)`, `.stylesheet(..)`, and
`.css_variable(..)`, on the panel or from a [theme plugin](plugins.md#themes).

## Languages

PolyPanel ships English, Arabic, French, and Spanish. Set the default language, the languages users can switch to, and
translations for your own labels:

```rust
Panel::make()
    .locale("en")
    .locales(["en", "ar", "fr", "es"])
    .translations("ar", [("Products", "المنتجات"), ("Price", "السعر")])
```

With more than one language, the top bar has a language menu, which stores the choice in the
session. PolyPanel translates its own interface, and looks up resource labels, field labels, column
labels, navigation groups, and notifications in the panel's translations. Translations can hold
`:name` placeholders. PolyPanel's own text has no built-in translation in other languages yet, so a
panel in German, say, shows it in English until you add it with `.translations("de", ..)`.

Arabic, Hebrew, Persian and Urdu are laid out right to left. PolyPanel sets `<html lang dir>`, and its
components use logical spacing, so the layout mirrors without any work on your part.

![Arabic](screenshots/rtl.png)

## Several panels

One application can serve several panels, such as an admin panel and a panel for the support
team. Give each its own id and path, and serve them from one provider:

```rust
providers.add(
    PolyPanelServiceProvider::new(admin::panel()).panel(support::panel()),
);

// src/support/mod.rs
pub fn panel() -> Panel {
    Panel::make()
        .id("support")
        .path("/support")
        .brand_name("PolyPanel Support")
        .primary_color("sky")
        .login::<User>()
        .can_access(|viewer| viewer.user::<User>().is_some_and(|user| user.is_staff))
        .resource(CustomerResource)
        .navigation_item(NavigationItem::make("Admin panel", "/admin").icon("cog-6-tooth"))
        .build()
}
```

Each panel has its own resources, pages, widgets, navigation, colors, languages, and plugins, and
the same resource may be in several. Its links, redirects, and notifications stay under its path:
a customer saved in `/support/customers` goes back to `/support/customers`, and an import or
export queued there links to `/support/...`. Two panels with the same id or path stop the
application at startup.

Panels with a login share Laravel's session, so a user logged in to one is logged in to the
others with the same user type; `can_access` decides which of them they may use.

In your own handlers, `CurrentPanel` is the panel the request's URL is under, and
`Inject<Panels>` every panel:

```rust
use polypanel::{CurrentPanel, Panels};

pub async fn report(panel: CurrentPanel, request: Request) -> laravel::Result<Response> {
    let viewer = panel.viewer(&request).await?;
    // ...
}

let support = panels.get("support");
let panel = panels.for_path("/support/customers");
```

`Inject<Panel>` is the first panel the provider was given.
