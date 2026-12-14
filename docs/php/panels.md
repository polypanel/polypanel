# Panels & dashboard (PHP)

Register one or more panels using `PolyPanel::register()` in `AppServiceProvider::boot()`. Each
panel needs a unique `id` and `path`.

```php
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Panel;
use PolyPanel\Widgets\Stat;

PolyPanel::register(
    Panel::make('admin')
        ->path('/admin')
        ->brandName('Acme')
        ->brandLogo('/images/logo.svg', '/images/logo-dark.svg', '1.75rem')
        ->favicon('/favicon.ico')
        ->primaryColor('amber')
        ->sidebarCollapsible()
        ->unsavedChangesAlerts()
        ->authenticated()
        ->canAccess(fn ($user) => (bool) $user?->is_admin)
        ->resources([ProductResource::class, CategoryResource::class])
        ->widgets([
            Stat::count('Products', 'products')->icon('shopping-bag')->color('primary'),
            Stat::sum('Total Stock', 'products', 'stock')->color('success'),
            Stat::avg('Average Price', 'products', 'price')->prefix('$')->color('warning'),
            Stat::make('Active Alerts', fn () => 3)->color('danger')->polling(30),
        ])
);
```

## Layout options

- `sidebarCollapsible(true)` — lets users fold the sidebar to icons.
- `topNavigation(true)` — moves navigation into the top bar.
- `unsavedChangesAlerts(true)` — warns before leaving a dirty form.

## Authentication & panel access

- `authenticated()` attaches Laravel's `auth` middleware to panel routes (customizable via
  `authMiddleware([...])`).
- `middleware([...])` customizes the base middleware stack (defaults to `['web']`).
- `canAccess(fn (?Authenticatable $user): bool => ...)` returns `403` when denied.

## Localization & RTL

```php
Panel::make('admin')
    ->locale('en')
    ->locales(['en', 'ar', 'fr', 'es'])
    ->translations('ar', [
        'Products' => 'المنتجات',
        'Price' => 'السعر',
    ])
```

When more than one locale is configured, the top bar displays a language switcher that posts to
`/{path}/locale` and stores the choice in the session. Arabic (`ar`), Hebrew (`he`), Persian (`fa`),
and Urdu (`ur`) automatically enable `rtl` layout.

## Dashboard widgets

Available `Stat` constructors:

- `Stat::count(string $label, string $table)`
- `Stat::sum(string $label, string $table, string $column)`
- `Stat::avg(string $label, string $table, string $column)`
- `Stat::make(string $label, int|float|Closure $value)`

Chain `->description(...)`, `->color(...)`, `->icon(...)`, `->prefix(...)`, and `->polling($seconds)`
(which refreshes via `GET /{path}/widgets/{id}`).
