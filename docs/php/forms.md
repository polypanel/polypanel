# Forms (PHP)

Define a resource's create and edit form in `form(Form $form): Form`:

```php
use PolyPanel\Forms\Checkbox;
use PolyPanel\Forms\DatePicker;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\Grid;
use PolyPanel\Forms\Hidden;
use PolyPanel\Forms\Section;
use PolyPanel\Forms\Select;
use PolyPanel\Forms\Textarea;
use PolyPanel\Forms\TextInput;
use PolyPanel\Forms\Toggle;

public function form(Form $form): Form
{
    return $form->columns(2)->schema([
        Section::make('Details')->columns(2)->schema([
            TextInput::make('name')->required()->maxLength(255),
            TextInput::make('sku')->label('SKU')->required()->unique(),
            Textarea::make('description')->rows(4)->columnSpanFull(),
            TextInput::make('price')->numeric()->required()->minValue(0)->step(0.01)->prefix('$'),
            Select::make('status')
                ->options(['draft' => 'Draft', 'published' => 'Published'])
                ->required()
                ->default('draft'),
            Toggle::make('is_featured')->label('Featured'),
        ]),
    ]);
}
```

## Available fields

- `TextInput::make($name)` — `email()`, `password()`, `numeric()`, `minLength()`, `maxLength()`,
  `minValue()`, `maxValue()`, `step()`, `prefix()`, `suffix()`, `prefixIcon()`, `suffixIcon()`,
  `revealable()`, `mask()`, `autocomplete()`, `unique()`.
- `Textarea::make($name)` — `rows()`, `minLength()`, `maxLength()`.
- `Select::make($name)` — `options([...])`, `searchable()`, `multiple()`.
- `Toggle::make($name)` and `Checkbox::make($name)`.
- `DatePicker::make($name)`, `DateTimePicker::make($name)`, `TimePicker::make($name)`.
- `Hidden::make($name)`.

## Layouts

- `Section::make($heading)->description(...)->columns(2)->collapsible()->collapsed()->schema([...])`
- `Grid::make($columns)->schema([...])`

## Automatic validation & password handling

Validation rules are built automatically from your fields (`required()`, `email()`, `numeric()`,
`minLength()`, `maxLength()`, `minValue()`, `maxValue()`, `options()`, `unique()`, plus custom
`rules([...])`).

- `unique()` automatically ignores the current record's primary key on update.
- `password()` fields are hashed with `Hash::make()`, never sent back to the edit form, and left
  unchanged when submitted blank on edit.

## Conditional visibility

Use `visibleWhen($field, $value)` or `visibleWhenFilled($field)` to show or hide a field based on
another field's value. Hidden fields are excluded from server-side validation and saving.
