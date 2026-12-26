# Getting started with PHP

## Requirements

- PHP 8.3 or newer
- Laravel 11, 12, or 13
- Node.js 22 or newer, with Vite, React 19, and Tailwind CSS 4

## 1. Install the packages

`polypanel/laravel` isn't on Packagist yet, and `@polypanel/react` isn't on npm. Until they are, clone
the repository next to your application and install both from there:

```shell
git clone https://github.com/polypanel/polypanel.git ../polypanel

composer config repositories.polypanel path ../polypanel/backends/laravel-php
composer require polypanel/laravel:@dev

npm install react react-dom @inertiajs/react @vitejs/plugin-react
npm install --install-links ../polypanel/packages/polypanel-core ../polypanel/packages/polypanel-react
```

Laravel discovers the service provider on its own.

## 2. Create the page files

```shell
php artisan polypanel:install
```

This writes one-line files to `resources/js/pages/PolyPanel/`, one for each page PolyPanel renders:

```tsx
export { default } from '@polypanel/react/pages/ListRecords';
```

The command creates `Dashboard`, `ListRecords`, `CreateRecord`, `EditRecord`, `ViewRecord`, and
`ModuleBuilder`. If your panel uses [the built-in login](panels.md#login-and-registration), add
`Login`, `Register`, and `EditProfile` the same way.

## 3. Set up Inertia

If your application doesn't use Inertia yet, create its middleware:

```shell
php artisan inertia:middleware
```

Register it in `bootstrap/app.php`:

```php
use App\Http\Middleware\HandleInertiaRequests;

->withMiddleware(function (Middleware $middleware): void {
    $middleware->web(append: [HandleInertiaRequests::class]);
})
```

In `app/Http/Middleware/HandleInertiaRequests.php`, share the messages PolyPanel shows after a save or
an action:

```php
public function share(Request $request): array
{
    return [
        ...parent::share($request),
        'flash' => [
            'polypanel' => fn () => $request->session()->get('polypanel'),
        ],
    ];
}
```

The root view is `resources/views/app.blade.php`. The script applies the saved dark mode before the
page is drawn:

```html
<!DOCTYPE html>
<html lang="{{ str_replace('_', '-', app()->getLocale()) }}">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <script>
        (function () {
            var theme = localStorage.getItem('polypanel.theme');
            if (theme === 'dark' || (theme !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches)) {
                document.documentElement.classList.add('dark');
            }
        })();
    </script>
    @viteReactRefresh
    @vite(['resources/css/app.css', 'resources/js/app.tsx'])
    @inertiaHead
</head>
<body class="font-sans antialiased">
    @inertia
</body>
</html>
```

## 4. Set up the frontend

`vite.config.js` needs React, Tailwind, and the `app.tsx` entry:

```js
import { defineConfig } from 'vite';
import laravel from 'laravel-vite-plugin';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
    plugins: [
        laravel({ input: ['resources/css/app.css', 'resources/js/app.tsx'], refresh: true }),
        react(),
        tailwindcss(),
    ],
});
```

`resources/css/app.css` imports the theme, and lets Tailwind find the classes PolyPanel uses:

```css
@import 'tailwindcss';
@import '@polypanel/react/theme.css';

@source '../js';
@source '../../node_modules/@polypanel/react/src';
```

`resources/js/app.tsx` finds the page files:

```tsx
import '../css/app.css';
import { createInertiaApp } from '@inertiajs/react';
import { createRoot } from 'react-dom/client';

const pages = import.meta.glob('./pages/**/*.tsx', { eager: true });

void createInertiaApp({
    resolve: (name) => pages[`./pages/${name}.tsx`],
    setup({ el, App, props }) {
        createRoot(el).render(<App {...props} />);
    },
});
```

## 5. Create a resource

A resource manages the records of one Eloquent model. With a `Product` model and its table in place:

```shell
php artisan make:polypanel-resource Product
```

This creates `app/PolyPanel/Resources/ProductResource.php` with a `name` field and a `name` column to
start from.

## 6. Register a panel

In `app/Providers/AppServiceProvider.php`:

```php
use App\PolyPanel\Resources\ProductResource;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Panel;
use PolyPanel\Widgets\Stat;

public function boot(): void
{
    PolyPanel::register(
        Panel::make('admin')
            ->path('/admin')
            ->brandName('Acme')
            ->resources([ProductResource::class])
            ->widgets([
                Stat::count('Products', 'products')->icon('shopping-bag'),
            ])
    );
}
```

Build the assets, start the server, and open `/admin`:

```shell
npm run build
php artisan serve
```

> **Warning:** this panel is open to everyone. Add [a login and an access rule](panels.md#login-and-registration)
> before you deploy it.

## Commands

| Command | What it does |
| --- | --- |
| `polypanel:install` | creates the page files |
| `make:polypanel-resource {name}` | creates a resource class |
| `polypanel:schemas-table` | creates the migration for stored schemas |
| `polypanel:dynamic-tables` | creates the migration for dynamic records, their indexes, and revisions |
| `polypanel:compile` | compiles resources and JSON files into stored schemas |
| `polypanel:schemas` | lists stored schemas and their versions |
| `polypanel:reindex {schema_key?}` | rebuilds the search index of dynamic records |
| `polypanel:eject {schema_key}` | turns a dynamic module into PHP code |

The last six belong to [the schema engine](modules.md), which you only need for modules built at runtime.
