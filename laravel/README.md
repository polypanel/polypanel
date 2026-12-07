# PolyPanel for Laravel (`polypanel/laravel`)

Filament-style admin panels for Laravel, served over [Inertia](https://inertiajs.com) and rendered by [`@polypanel/react`](../packages/polypanel-react).

Read the full PHP/Laravel guides in [`docs/php/`](../docs/php/README.md).

## Quick start

1. Register a panel in your `AppServiceProvider::boot()`:

```php
use App\PolyPanel\Resources\ProductResource;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Panel;
use PolyPanel\Widgets\Stat;

PolyPanel::register(
    Panel::make('admin')
        ->path('/admin')
        ->brandName('Acme')
        ->primaryColor('amber')
        ->authenticated()
        ->locale('en')
        ->locales(['en', 'ar'])
        ->translations('ar', ['Products' => 'المنتجات'])
        ->resources([
            ProductResource::class,
        ])
        ->widgets([
            Stat::count('Products', 'products')->icon('shopping-bag'),
        ])
);
```

2. Publish the Inertia page stubs:

```bash
php artisan polypanel:install
```

3. Generate a resource:

```bash
php artisan make:polypanel-resource Product
```

## Running tests

```bash
composer install
vendor/bin/phpunit
```
