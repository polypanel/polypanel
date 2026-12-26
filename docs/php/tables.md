# Tables in PHP

A resource's `table()` sets the columns, filters, and sorting of its list page.

```php
use PolyPanel\Tables\IconColumn;
use PolyPanel\Tables\SelectFilter;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TernaryFilter;
use PolyPanel\Tables\TextColumn;

public function table(Table $table): Table
{
    return $table
        ->columns([
            TextColumn::make('name')->searchable()->sortable()->description('sku'),
            TextColumn::make('category.name')->label('Category'),
            TextColumn::make('price')->money('USD')->sortable(),
            TextColumn::make('status')->colors(['draft' => 'gray', 'published' => 'success']),
            IconColumn::make('is_featured')->label('Featured')->boolean(),
        ])
        ->filters([
            SelectFilter::make('status')->options(['draft' => 'Draft', 'published' => 'Published']),
            TernaryFilter::make('is_featured')->label('Featured'),
        ])
        ->defaultSort('name');
}
```

## Columns

| Column | Methods of its own |
| --- | --- |
| `TextColumn` | `money('USD')`, `numeric($decimals)`, `date()`, `dateTime()`, `since()`, `badge()`, `colors([...])` |
| `IconColumn` | `boolean()`: a check or a cross |
| `ImageColumn` | `disk('public')`, `circular()`, `size($pixels)` |
| `ToggleColumn`, `SelectColumn` | [editable in the list](#editing-in-the-list) |

A name with a dot, such as `category.name`, shows a column of a relationship. The relationship is loaded
with the list, so there is no query per row.

Every column has these methods:

| Method | What it does |
| --- | --- |
| `label()` | the heading |
| `searchable()` | the search box looks in it, relationship columns included |
| `sortable()` | the heading sorts by it; only for the table's own columns |
| `description('sku')` | another column's value, under this one |
| `limit(40)` | cuts long text |
| `tooltip('...')` | text shown on hover |
| `alignment('end')` | `start`, `center`, or `end` |
| `toggleable()` | lets users hide it |
| `group('Pricing')` | a heading above several columns |

Search and sort only accept the columns marked for them, whatever the URL asks for.

## Editing in the list

```php
ToggleColumn::make('is_featured'),
SelectColumn::make('status')->options(['draft' => 'Draft', 'published' => 'Published']),
```

A change is saved at once, for users who pass the resource's `canEdit` and the column's
[field permissions](forms.md#field-permissions). It doesn't run the `mutateFormDataBeforeSave` and
`afterSave` hooks.

## Filters

```php
SelectFilter::make('status')->options(['draft' => 'Draft', 'published' => 'Published'])->multiple(),
SelectFilter::make('category_id')->label('Category')->relationship(Category::class, 'name'),
TernaryFilter::make('is_featured'),
```

A filter uses the column it is named after, or another set with `column()`. `TernaryFilter` offers yes,
no, or all, for true and false columns. Active filters show above the table, each with a button to remove
it.

For another kind of filter, extend `PolyPanel\Tables\Filter` with an `apply()` that changes the query, and
a `toArray()` that describes a `select` or `ternary` input.

Models with soft deletes get a **Deleted records** filter on their own.

## Table options

| Method | Default |
| --- | --- |
| `defaultSort('created_at', descending: true)` | by the primary key |
| `perPageOptions([25, 50, 100])` | `[10, 25, 50]`; the first is used until the user picks another |
| `striped()` | off |
| `bulkDelete(false)` | on, for records the user can delete |
| `exportable()` | off |
| `actions()`, `bulkActions()`, `headerActions()` | see [actions](actions.md) |

## CSV export

`exportable()` adds a button that downloads the table's columns as a CSV file: the selected records, or
all of them. Image columns and columns the user can't see are left out. Values that a spreadsheet could
read as a formula are escaped.

The export follows the search box, but not the filters. It is built while the user waits, so it suits
tables of thousands of rows, not millions.
