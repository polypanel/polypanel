# Resources (PHP)

A resource extends `PolyPanel\Resource` and points to an Eloquent model:

```php
namespace App\PolyPanel\Resources;

use App\Models\Product;
use PolyPanel\Forms\Form;
use PolyPanel\Resource;
use PolyPanel\Tables\Table;

class ProductResource extends Resource
{
    public function model(): string
    {
        return Product::class;
    }

    public function navigationIcon(): string
    {
        return 'shopping-bag';
    }

    public function navigationGroup(): ?string
    {
        return 'Catalog';
    }

    public function recordTitleAttribute(): ?string
    {
        return 'name';
    }
}
```

## Conventions & overrides

- `slug()` defaults to the slugified table name (e.g. `products`).
- `pluralLabel()` and `label()` are derived from the table name (`Products`, `Product`).
- `query()` returns `Model::query()` and can be overridden to scope records.
- `navigationBadge()` can return `['text' => '12', 'color' => 'primary']`.
- `simple()` returns `true` to manage records in modals on the list page.

## Authorization hooks

Override any of these methods to restrict actions per user and per record. Disallowed buttons are
hidden in the UI, routes return `403`, and bulk deletes skip unauthorized records:

```php
public function canViewAny(?Authenticatable $user): bool;
public function canCreate(?Authenticatable $user): bool;
public function canView(?Authenticatable $user, Model $record): bool;
public function canEdit(?Authenticatable $user, Model $record): bool;
public function canDelete(?Authenticatable $user, Model $record): bool;
public function canRestore(?Authenticatable $user, Model $record): bool;
public function canForceDelete(?Authenticatable $user, Model $record): bool;
```

## Lifecycle hooks

All writes and hooks execute inside `DB::transaction()`:

- `mutateFormDataBeforeCreate(array $data): array`
- `mutateFormDataBeforeSave(array $data, Model $record): array`
- `afterCreate(Model $record): void`
- `afterSave(Model $record): void`
- `beforeDelete(Model $record): void`
- `afterDelete(Model $record): void`
- `afterRestore(Model $record): void`

## Soft deletes

If your Eloquent model uses `Illuminate\Database\Eloquent\SoftDeletes`, PolyPanel automatically:

- Adds a **Deleted records** (`Without deleted` / `With deleted` / `Only deleted`) filter.
- Disables editing on trashed records while keeping them viewable.
- Enables **Restore** (`POST /{resource}/{id}/restore`) and **Force delete**
  (`DELETE /{resource}/{id}/force`).
