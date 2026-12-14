# Getting started (Laravel / PHP)

## Requirements

- PHP 8.3+
- Laravel 11, 12, or 13
- Node.js 22+ with Vite, React 19, and Tailwind CSS v4

## 1. Install the PHP package

Until `polypanel/laravel` is published on Packagist, install it from a local path or Git repository:

```bash
composer config repositories.polypanel path ../laravel
composer require polypanel/laravel:@dev
```

Laravel auto-discovers `PolyPanel\PolyPanelServiceProvider`.

## 2. Install the React frontend

```bash
npm install react react-dom @inertiajs/react @vitejs/plugin-react github:polypanel/react
```

## 3. Publish Inertia page stubs

```bash
php artisan polypanel:install
```

This creates one-line page files under `resources/js/pages/PolyPanel/` (`Dashboard.tsx`,
`ListRecords.tsx`, `CreateRecord.tsx`, `EditRecord.tsx`, and `ViewRecord.tsx`):

```tsx
export { default } from '@polypanel/react/pages/ListRecords';
```

## 4. Configure Inertia, CSS, and Vite

Share flash notifications in `app/Http/Middleware/HandleInertiaRequests.php`:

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

Import the PolyPanel theme and let Tailwind scan `@polypanel/react` in `resources/css/app.css`:

```css
@import 'tailwindcss';
@import '@polypanel/react/theme.css';

@source '../js';
@source '../../node_modules/@polypanel/react/src';
```

Resolve the pages in `resources/js/app.tsx`:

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

## 5. Create a resource and register a panel

```bash
php artisan make:polypanel-resource Product
```

Register your panel in `App\Providers\AppServiceProvider::boot()`:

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
            ->primaryColor('amber')
            ->resources([ProductResource::class])
            ->widgets([Stat::count('Products', 'products')->icon('shopping-bag')])
    );
}
```

Build the frontend and start the server:

```bash
npm run build
php artisan serve
```

Visit `/admin` to open your panel.
