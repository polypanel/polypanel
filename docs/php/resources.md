# Resources in PHP

A resource manages the records of one Eloquent model through a list page, a create page, an edit page,
and a view page. Create one with `php artisan make:polypanel-resource Product`, then add it to a panel
with `->resources([ProductResource::class])`.

```php
namespace App\PolyPanel\Resources;

use App\Models\Product;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\TextInput;
use PolyPanel\Resource;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TextColumn;

class ProductResource extends Resource
{
    public function model(): string
    {
        return Product::class;
    }

    public function recordTitleAttribute(): ?string
    {
        return 'name';
    }

    public function form(Form $form): Form
    {
        return $form->schema([
            TextInput::make('name')->required(),
        ]);
    }

    public function table(Table $table): Table
    {
        return $table->columns([
            TextColumn::make('name')->searchable()->sortable(),
        ]);
    }
}
```

`model()` is the only method you must write. See [forms](forms.md), [tables](tables.md), and
[infolists](infolists.md) for the rest of the pages.

PolyPanel saves with `forceFill()`, so the model's `$fillable` doesn't limit the form: the form's fields
do. Fields that hold lists, such as repeaters, need an `array` cast on the model.

## Labels and navigation

| Method | Default | What it is |
| --- | --- | --- |
| `slug()` | the table's name, `products` | the resource's part of the URL |
| `label()` | `Product` | one record |
| `pluralLabel()` | `Products` | the sidebar and list page title |
| `navigationIcon()` | `rectangle-stack` | the sidebar icon |
| `navigationGroup()` | none | the sidebar heading it goes under |
| `navigationBadge()` | none | a badge, such as `['text' => '12', 'color' => 'warning']` |
| `recordTitleAttribute()` | none | the column that names a record |
| `simple()` | `false` | manage records in modals on the list page |

## Choosing the records

`query()` returns the Eloquent query behind every page. Narrow it to hide records from the panel:

```php
public function query(): Builder
{
    return parent::query()->where('archived', false);
}
```

Call `parent::query()`, which keeps [tenants](tenancy.md) apart.

## Authorization

By default, everyone who can open the panel can do everything. Override these methods to change that:

```php
public function canViewAny(?Authenticatable $user): bool
{
    return $user?->can('viewAny', Product::class) ?? false;
}

public function canDelete(?Authenticatable $user, Model $record): bool
{
    return $user?->can('delete', $record) ?? false;
}
```

| Method | Controls |
| --- | --- |
| `canViewAny($user)` | the list page, the sidebar item, global search, and exports |
| `canCreate($user)` | the create page |
| `canView($user, $record)` | the view page and record actions |
| `canEdit($user, $record)` | the edit page, inline columns, and changes to related records |
| `canDelete($user, $record)` | delete and bulk delete |
| `canRestore($user, $record)`, `canForceDelete($user, $record)` | deleted records |

PolyPanel doesn't look for Laravel policies by itself: call them from these methods, as above. A refused
request gets a `403`, and a bulk delete skips the records the user can't delete.

`canEdit` doesn't cover [custom actions](actions.md#who-can-run-an-action). To limit single fields, use
[field permissions](forms.md#field-permissions).

## Lifecycle hooks

Change the data before it is saved, or do more work after:

```php
public function mutateFormDataBeforeCreate(array $data): array
{
    $data['created_by'] = auth()->id();

    return $data;
}

public function afterCreate(Model $record): void
{
    $record->histories()->create(['event' => 'created']);
}
```

| Hook | Runs |
| --- | --- |
| `mutateFormDataBeforeCreate(array $data)` | after validation, before a new record is saved |
| `mutateFormDataBeforeSave(array $data, Model $record)` | after validation, before an edit is saved |
| `afterCreate($record)`, `afterSave($record)` | in the transaction, after the record and its relationships are saved |
| `beforeDelete($record)`, `afterDelete($record)` | in the transaction, around a delete |
| `afterRestore($record)` | in the transaction, after a restore |

The `before…`/`after…` hooks share a database transaction with the change: an exception in one undoes it.
Dispatch jobs from them with `->afterCommit()`.

## Soft deletes

When the model uses `SoftDeletes`, the list page gets a **Deleted records** filter, and deleted records
can be viewed, restored, or deleted for good. They can't be edited.

## Relation managers

A relation manager lists a record's related records under its edit and view pages. It works with
`HasMany` and `BelongsToMany` relationships:

```php
use PolyPanel\RelationManagers\RelationManager;

public function relations(): array
{
    return [
        RelationManager::make('notes')
            ->title('Notes')
            ->formUsing(fn (Form $form): Form => $form->schema([
                TextInput::make('body')->required(),
            ]))
            ->tableUsing(fn (Table $table): Table => $table->columns([
                TextColumn::make('body')->searchable(),
            ])),

        RelationManager::make('tags')
            ->attachable()
            ->recordTitleAttribute('name')
            ->formUsing(fn (Form $form): Form => $form->schema([
                TextInput::make('name')->required(),
            ]))
            ->tableUsing(fn (Table $table): Table => $table->columns([
                TextColumn::make('name')->searchable(),
            ])),
    ];
}
```

- `make()` takes the name of the relationship's method on the model.
- `attachable()` lets users attach existing records to a `BelongsToMany` relationship, and detach them.
  `recordTitleAttribute()` is the column shown in the list to choose from.
- `canCreate(false)`, `canEdit(false)`, and `canDelete(false)` remove those buttons.

Changing related records also needs `canEdit` on the record they belong to. For rules that depend on the
user or the record, extend the class, and list it as `NotesRelationManager::class`:

```php
class NotesRelationManager extends RelationManager
{
    protected string $relationship = 'notes';

    public function __construct(string $relationship = 'notes')
    {
        parent::__construct($relationship);
    }

    public function allowsDelete(?Authenticatable $user, Model $owner, Model $related): bool
    {
        return $related->user_id === $user?->id;
    }
}
```

It can also override `form()`, `table()`, `allowsCreate()`, `allowsEdit()`, `allowsAttach()`, and
`allowsDetach()`.

## Global search

The search box in the top bar looks through every resource with a `recordTitleAttribute()`, and shows up
to five records of each. Choose other columns, including those of a relationship, and add details to each
result:

```php
public function globallySearchableAttributes(): array
{
    return ['name', 'sku', 'category.name'];
}

public function globalSearchDetails(Model $record): array
{
    return ['Status' => $record->status];
}
```

Return an empty array from `globallySearchableAttributes()` to leave a resource out. Records of
[dynamic modules](modules.md) aren't searched.
