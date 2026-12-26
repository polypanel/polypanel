# PolyPanel for Laravel (PHP)

PolyPanel builds Filament-style admin panels for **Laravel 11, 12, and 13**. You describe panels,
resources, forms, and tables in PHP, and PolyPanel serves the pages through
[Inertia](https://inertiajs.com) with the React components of
[`@polypanel/react`](../frontend.md). There is no Livewire.

```php
class ProductResource extends Resource
{
    public function model(): string
    {
        return Product::class;
    }

    public function form(Form $form): Form
    {
        return $form->schema([
            TextInput::make('name')->required()->maxLength(255),
            TextInput::make('price')->numeric()->required()->prefix('$'),
        ]);
    }

    public function table(Table $table): Table
    {
        return $table->columns([
            TextColumn::make('name')->searchable()->sortable(),
            TextColumn::make('price')->money('USD')->sortable(),
        ]);
    }
}
```

## Guides

1. [Getting started](getting-started.md): install the package, set up the frontend, and create your
   first resource.
2. [Panels](panels.md): path, branding, login, access, roles, languages, and several panels in one
   application.
3. [Resources](resources.md): Eloquent models, authorization, lifecycle hooks, soft deletes, relation
   managers, and global search.
4. [Forms](forms.md): fields, layouts, validation, relationships, uploads, and field permissions.
5. [Tables](tables.md): columns, inline editing, filters, search, sorting, and CSV export.
6. [Actions](actions.md): record, bulk, and header actions with confirmation and modal forms.
7. [View pages and infolists](infolists.md): read-only record pages.
8. [Dashboard](dashboard.md): stats, charts, and table widgets.
9. [Multi-tenancy](tenancy.md): records split between teams, in one database or many.
10. [Schema engine and dynamic modules](modules.md): compiled schemas, modules stored as JSON, the
    visual builder, computed fields, workflows, and revisions.
11. [Testing](testing.md): test your panel with PHPUnit and Inertia's assertions.
12. [Roadmap](roadmap.md): what is done and what comes next.

## Not in the PHP package yet

These exist in PolyPanel for Rust only, for now:

- CSV imports, queued exports, and database notifications;
- password reset, email verification, and multi-factor authentication;
- custom pages and plugins;
- tenant registration, tenant profiles, tenant domains, and billing;
- summaries, reordering, and the query builder filter in tables.

## Colors and icons

Colors of badges, stats, charts, and actions are one of `primary`, `success`, `warning`, `danger`,
`info`, and `gray`. Icons are [Heroicons](https://heroicons.com) names, such as `shopping-bag` or
`users`.

## Demo application

[`demos/laravel-php`](https://github.com/polypanel/polypanel/tree/main/demos/laravel-php) is a Laravel
13 application with products and categories, dashboard stats, and English and Arabic.
