# Panels in PHP

A panel is an admin area: a path, a brand, a sidebar, and the resources and widgets it serves. Register
it in the `boot` method of `AppServiceProvider`:

```php
use App\PolyPanel\Resources\CategoryResource;
use App\PolyPanel\Resources\ProductResource;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Panel;
use PolyPanel\Widgets\Stat;

PolyPanel::register(
    Panel::make('admin')
        ->path('/admin')
        ->brandName('Acme')
        ->primaryColor('amber')
        ->login()
        ->canAccess(fn ($user): bool => (bool) $user?->is_admin)
        ->resources([ProductResource::class, CategoryResource::class])
        ->widgets([Stat::count('Products', 'products')])
);
```

An application can have several panels. Each needs its own id, given to `make()`, and its own path.
Registering two with the same id or path throws an exception.

## Branding and layout

| Method | What it does |
| --- | --- |
| `brandName('Acme')` | the name at the top of the sidebar and on the login page |
| `brandLogo($url, $darkUrl, $height)` | a logo in place of the name; the dark one and the height (`1.5rem`) are optional |
| `favicon('/favicon.ico')` | the browser tab's icon |
| `primaryColor('amber')` | the color of buttons, links, and active items |
| `sidebarCollapsible()` | lets users fold the sidebar to icons |
| `topNavigation()` | moves the navigation to the top bar |
| `unsavedChangesAlerts()` | warns before leaving a form with changes |

The sidebar lists the resources the user can see, in the order you registered them. Each resource sets
[its own icon, group, and badge](resources.md#labels-and-navigation).

## Login and registration

`login()` adds a login page at `/admin/login`, a logout link, and a profile page where users change
their name, email, and password. Guests are sent to the login page.

```php
Panel::make('admin')
    ->login()
    ->registration()
```

`registration()` adds `/admin/register`, open to anyone, so use it with an access rule. It creates a
user of the model in `config('auth.providers.users.model')`.

These pages need their page files, in `resources/js/pages/PolyPanel/`:

| File | Content |
| --- | --- |
| `Login.tsx` | `export { default } from '@polypanel/react/pages/Login';` |
| `Register.tsx` | `export { default } from '@polypanel/react/pages/Register';` |
| `EditProfile.tsx` | `export { default } from '@polypanel/react/pages/EditProfile';` |

If your application already has a login, use `authenticated()` instead. It adds Laravel's `auth`
middleware to the panel, which sends guests to your route named `login`. Change the middleware with
`authMiddleware(['auth:admin'])`.

## Who can open the panel

`canAccess()` gets the user, or `null` for a guest, and answers whether they may use the panel. Others
get a `403`, and the login form refuses them.

```php
->canAccess(fn (?User $user): bool => $user?->hasVerifiedEmail() ?? false)
```

A panel without `canAccess()` is open to every user, and without `login()` or `authenticated()` it is
open to guests too. What users may do with each record is up to
[the resource](resources.md#authorization).

The panel's routes use the `web` middleware group. Replace it with `middleware([...])`.

## Roles

[Field permissions](forms.md#field-permissions) compare role names. By default the panel reads them from
the user's `roles` (names, or models with a `name`) and `role`. To read them another way:

```php
->resolveRolesUsing(fn (?User $user): array => $user?->getRoleNames()->all() ?? [])
```

## Languages

```php
Panel::make('admin')
    ->locale('en')
    ->locales(['en', 'ar'])
    ->translations('ar', [
        'Products' => 'المنتجات',
        'Price' => 'السعر',
    ])
```

With more than one language, the top bar shows a switcher, and the choice is kept in the session. The
layout turns right-to-left in Arabic (`ar`), Hebrew (`he`), Persian (`fa`), and Urdu (`ur`).

`translations()` translates the labels you write, by their original text.

## Links to the panel

`PolyPanel::get('admin')->url('products', '5')` is `/admin/products/5`. In a
[tenant panel](tenancy.md), it adds the current tenant.

## More options

| Method | See |
| --- | --- |
| `tenant(...)` | [Multi-tenancy](tenancy.md) |
| `dynamicModules()`, `builder()` | [Dynamic modules](modules.md) |
| `useCompiledSchemas()` | [Compiled schemas](modules.md#compiled-schemas) |
