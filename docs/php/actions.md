# Actions in PHP

Actions are buttons that run your own PHP code. A resource adds them to its table:

```php
use PolyPanel\Actions\Action;
use PolyPanel\Actions\ActionContext;

public function table(Table $table): Table
{
    return $table
        ->columns([
            TextColumn::make('name'),
        ])
        ->actions([
            Action::make('publish')
                ->icon('check-circle')
                ->color('success')
                ->requiresConfirmation()
                ->visible(fn (Model $record): bool => $record->status !== 'published')
                ->action(function (ActionContext $context): void {
                    $context->record->update(['status' => 'published']);
                })
                ->successNotification('Product published.'),
        ]);
}
```

| Where | Added with | Runs on |
| --- | --- | --- |
| Record actions | `->actions([...])` | one record, from its row or view page |
| Bulk actions | `->bulkActions([...])` | the selected records |
| Header actions | `->headerActions([...])` | no record: a button at the top of the list |

Delete, bulk delete, and restore are built in. `->bulkDelete(false)` removes the bulk delete.

## What the code gets

The closure given to `action()` gets an `ActionContext`:

| Property | What it is |
| --- | --- |
| `$context->record` | the record, for a record action |
| `$context->records` | a collection of the records; empty for a header action |
| `$context->data` | the modal form's validated values, also read with `$context->get('price')` |
| `$context->user` | the signed-in user |

It runs in a database transaction, so an exception undoes its changes. After it, the user goes back to
the list with the success message.

```php
->bulkActions([
    Action::make('archive')
        ->icon('archive-box')
        ->requiresConfirmation()
        ->action(function (ActionContext $context): void {
            $context->records->each->update(['archived' => true]);
        }),
])
```

## Modal forms

`form()` asks for values first, with the same [fields](forms.md) as a resource's form. They are
validated on the server before your code runs:

```php
Action::make('reprice')
    ->slideOver()
    ->form([
        TextInput::make('price')->numeric()->required()->minValue(1),
    ])
    ->action(function (ActionContext $context): void {
        $context->record->update(['price' => $context->get('price')]);
    })
```

| Method | What it does |
| --- | --- |
| `requiresConfirmation()` | asks before running |
| `modalHeading()`, `modalDescription()`, `modalSubmitLabel()` | the modal's texts |
| `modalWidth('xl')` | the modal's width |
| `slideOver()` | opens the modal from the side of the page |

## Who can run an action

`visible()` decides whether an action shows for a record and a user. It is checked again on the server
when the action runs, so it is the place for authorization:

```php
Action::make('refund')
    ->visible(fn (?Model $record, ?User $user): bool => $user?->can('refund', $record) ?? false)
```

- A record action needs `canView` on the record; it doesn't check `canEdit`.
- A bulk action only gets the selected records for which `visible()` is true.
- A header action has no record, so `visible()` gets `null` for it.

## Copying a record

`Action::replicate()` copies the record. With a form, its values replace the copied ones, and
`excludeAttributes()` leaves columns out:

```php
Action::replicate('duplicate')
    ->excludeAttributes(['views'])
    ->form([
        TextInput::make('sku')->label('SKU')->required()->unique(),
    ])
```

Code given to `action()` runs after the copy is saved, with the copy as its record.

## Groups, styles, and shortcuts

`ActionGroup` puts several actions in one menu:

```php
use PolyPanel\Actions\ActionGroup;

->actions([
    Action::make('publish'),
    ActionGroup::make([
        Action::make('reprice'),
        Action::replicate('duplicate'),
    ])->label('More'),
])
```

- `button()`, `link()`, and `iconButton()` change how an action looks.
- `keyBindings(['mod+shift+r'])` runs it from the keyboard; `mod` is Ctrl, or Command on a Mac.
- `deselectRecordsAfterCompletion(false)` keeps the rows selected after a bulk action.
