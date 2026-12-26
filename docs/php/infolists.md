# View pages and infolists in PHP

Each record has a read-only page at `/admin/{resource}/{id}`. Without an infolist, it shows the fields of
the resource's form, with their sections and tabs, and leaves out passwords and hidden fields.

Write `infolist()` to choose what the page shows:

```php
use PolyPanel\Forms\Section;
use PolyPanel\Infolists\IconEntry;
use PolyPanel\Infolists\ImageEntry;
use PolyPanel\Infolists\Infolist;
use PolyPanel\Infolists\TextEntry;

public function infolist(Infolist $infolist): ?Infolist
{
    return $infolist->schema([
        Section::make('Overview')->columns(2)->schema([
            ImageEntry::make('cover_image')->circular()->size(80),
            TextEntry::make('name')->copyable(),
            TextEntry::make('category.name')->label('Category'),
            TextEntry::make('price')->money('USD'),
            TextEntry::make('status')->colors([
                'draft' => 'gray',
                'published' => 'success',
            ]),
            TextEntry::make('created_at')->dateTime(),
            IconEntry::make('is_featured')->label('Featured')->boolean(),
        ]),
    ]);
}
```

A name with a dot, such as `category.name`, reads a relationship, which is loaded for you.

## Entries

| Entry | Methods |
| --- | --- |
| `TextEntry` | `money($currency)`, `numeric($decimals)`, `date()`, `dateTime()`, `colors([...])` |
| `IconEntry` | `boolean()`: a check or a cross |
| `ImageEntry` | `disk('public')`, `circular()`, `size($pixels)` |

All of them have `label()`, `columnSpan()`, `copyable()`, and `limit($characters)`. The
[layouts of forms](forms.md#layouts) work here too.

## Permissions

An entry for a field the user can't see is left out, following the form's
[field permissions](forms.md#field-permissions). An entry that isn't a field of the form can have
permissions of its own:

```php
TextEntry::make('margin')->numeric(2)->canViewRoles(['admin'])
```

The table's [record actions](actions.md) show at the top of the page, and the resource's
[relation managers](resources.md#relation-managers) under it.
