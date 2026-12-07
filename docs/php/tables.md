# Tables (PHP)

Define a resource's list table in `table(Table $table): Table`:

```php
use PolyPanel\Tables\IconColumn;
use PolyPanel\Tables\SelectColumn;
use PolyPanel\Tables\SelectFilter;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TernaryFilter;
use PolyPanel\Tables\TextColumn;
use PolyPanel\Tables\ToggleColumn;

public function table(Table $table): Table
{
    return $table
        ->columns([
            TextColumn::make('name')->searchable()->sortable()->description('sku'),
            TextColumn::make('price')->money('USD')->sortable(),
            TextColumn::make('status')->colors(['draft' => 'gray', 'published' => 'success']),
            IconColumn::make('is_featured')->boolean(),
        ])
        ->filters([
            SelectFilter::make('status')->options(['draft' => 'Draft', 'published' => 'Published']),
            TernaryFilter::make('is_featured')->label('Featured'),
        ])
        ->defaultSort('name')
        ->perPageOptions([10, 25, 50])
        ->striped();
}
```

## Columns

- `TextColumn`: `searchable()`, `sortable()`, `money('USD')`, `numeric($decimals)`, `date()`,
  `dateTime()`, `since()`, `badge()`, `colors([...])`, `description($column)`, `limit($chars)`,
  `toggleable()`, `tooltip(...)`, `alignment('start'|'center'|'end')`, `group(...)`.
- `IconColumn`: `boolean()`.

Only columns marked `searchable()` and `sortable()` are accepted in search and sort queries.

## Inline editable columns

- `ToggleColumn::make('is_featured')`
- `SelectColumn::make('status')->options([...])`

Changes are sent to `PATCH /{path}/{resource}/{id}/columns/{column}`, validated against the column's
rules, and checked against `canEdit()`.

## Filters

- `SelectFilter::make('status')->options([...])->multiple()`
- `TernaryFilter::make('is_featured')`
- Soft-deleting resources automatically receive a `trashed` filter.

Active filters appear above the table as removable indicator chips.
