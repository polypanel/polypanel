# View pages & infolists (PHP)

Every resource automatically gets a read-only view page at `/{path}/{resource}/{id}`.

## Automatic form mirroring

If you do not override `infolist()`, PolyPanel mirrors your `form()` layout and fields into a
read-only infolist automatically (omitting `password` and `hidden` fields).

## Custom infolists

Override `infolist(Infolist $infolist): ?Infolist` to customize the view page:

```php
use PolyPanel\Forms\Section;
use PolyPanel\Infolists\IconEntry;
use PolyPanel\Infolists\Infolist;
use PolyPanel\Infolists\TextEntry;

public function infolist(Infolist $infolist): ?Infolist
{
    return $infolist->columns(2)->schema([
        Section::make('Overview')->columns(2)->schema([
            TextEntry::make('name')->copyable(),
            TextEntry::make('price')->money('USD'),
            TextEntry::make('status')->colors([
                'draft' => 'gray',
                'published' => 'success',
            ]),
            IconEntry::make('is_featured')->label('Featured')->boolean(),
        ]),
    ]);
}
```
