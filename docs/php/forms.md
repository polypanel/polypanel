# Forms in PHP

A resource's `form()` lays out the fields of its create and edit pages. The fields also decide the
validation rules and which columns are saved.

```php
use PolyPanel\Forms\Form;
use PolyPanel\Forms\Section;
use PolyPanel\Forms\Select;
use PolyPanel\Forms\Textarea;
use PolyPanel\Forms\TextInput;
use PolyPanel\Forms\Toggle;

public function form(Form $form): Form
{
    return $form->schema([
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

`make()` takes the column's name. The label is made from it, unless you set one.

## Fields

| Field | Methods of its own |
| --- | --- |
| `TextInput` | see [text inputs](#text-inputs) |
| `Textarea` | `rows()`, `minLength()`, `maxLength()` |
| `Select` | see [selects and relationships](#selects-and-relationships) |
| `Toggle`, `Checkbox` | |
| `Radio` | `options([...])`, `inline()` |
| `CheckboxList` | `options([...])`, `columns()` |
| `DatePicker`, `DateTimePicker`, `TimePicker` | |
| `ColorPicker` | |
| `TagsInput` | a list of words |
| `KeyValue` | pairs of keys and values |
| `MarkdownEditor` | |
| `RichEditor` | `toolbarButtons(['bold', 'italic', 'link'])` |
| `FileUpload` | see [file uploads](#file-uploads) |
| `Repeater`, `Builder` | see [repeaters and builders](#repeaters-and-builders) |
| `Hidden` | |

`CheckboxList`, `TagsInput`, `KeyValue`, `Repeater`, `Builder`, and fields with `multiple()` save a list.
Store it in a JSON column, and cast it on the model:

```php
protected $casts = [
    'tags_list' => 'array',
];
```

Every field has these methods:

| Method | What it does |
| --- | --- |
| `label()`, `placeholder()`, `helperText()`, `hint($text, $icon)` | the texts around the field |
| `required()`, `unique()`, `rules([...])` | [validation](#validation) |
| `default($value)` | the value on the create page |
| `columnSpan(2)`, `columnSpanFull()` | the columns of the grid it takes |
| `disabled()`, `readOnly()` | shows the value; it is never validated or saved |
| `autofocus()` | puts the cursor in it when the page opens |
| `visibleWhen()`, `visibleWhenFilled()` | [shows it for some values of another field](#showing-fields-conditionally) |
| `permissions()` | [limits it to some roles](#field-permissions) |

### Text inputs

| Method | What it does |
| --- | --- |
| `email()`, `numeric()`, `password()` | the kind of text |
| `minLength()`, `maxLength()` | the length |
| `minValue()`, `maxValue()`, `step()` | the range of a number |
| `prefix()`, `suffix()`, `prefixIcon()`, `suffixIcon()` | text or an icon beside the input |
| `mask('99/99/9999')` | shapes what is typed: `9` is a digit, `a` a letter, and `*` either |
| `revealable()` | a button that shows the password |
| `autocomplete('tel')` | the browser's autocomplete hint |

A password is hashed before it is saved, and never sent back to the edit page. Left empty on an edit, it
stays as it was.

## Layouts

| Layout | Example |
| --- | --- |
| Section | `Section::make('Details')->description('...')->columns(2)->collapsible()->schema([...])` |
| Grid | `Grid::make(3)->schema([...])` |
| Tabs | `Tabs::make()->tabs([Tab::make('General')->icon('tag')->schema([...])])` |
| Wizard | `Wizard::make()->steps([Step::make('Account')->description('...')->schema([...])])` |

Layouts can hold other layouts. `collapsed()` starts a section closed, and `skippable()` lets users jump
between the steps of a wizard.

## Validation

The rules come from the fields: `required()`, `email()`, `numeric()`, lengths, ranges, and the options of
a select or radio. Add any other Laravel rule with `rules()`:

```php
use Illuminate\Validation\Rules\Password;

TextInput::make('slug')->required()->rules(['alpha_dash', 'lowercase']),
TextInput::make('password')->password()->required()->rules([Password::defaults()]),
```

`unique()` checks the resource's table, and ignores the record being edited. Give it a column when the
field has another name: `unique('email_address')`.

> **Important:** the server doesn't apply the rules of fields inside a `Repeater` or `Builder`. It only
> checks the number of items. Validate their content with `rules()` on the repeater, such as a closure
> rule.

## Selects and relationships

```php
Select::make('category_id')
    ->label('Category')
    ->relationship(Category::class, 'name')
```

`relationship()` takes a model or a table, the column to show, and the key column (`id`). The first 200
options are sent with the page. For more records, `remote()` searches on the server as the user types.

`createOptionForm()` adds a button that creates a related record without leaving the page:

```php
Select::make('category_id')
    ->relationship(Category::class, 'name')
    ->remote()
    ->createOptionForm([
        TextInput::make('name')->required(),
    ])
```

`pivot()` fills a `BelongsToMany` relationship, by the name of its method on the model:

```php
Select::make('tag_ids')
    ->label('Tags')
    ->relationship(Tag::class, 'name')
    ->pivot('tags')
```

Give this field a name that isn't a column: its values go to the pivot table.

Selects with options of their own can be `searchable()`, and `multiple()` to choose several.

## File uploads

```php
FileUpload::make('cover_image')
    ->image()
    ->disk('public')
    ->directory('covers')
    ->maxSize(2048)
```

A file is uploaded when the user chooses it, to a disk of `config/filesystems.php`, and the field saves
its path. For the `public` disk, run `php artisan storage:link` once.

| Method | Default |
| --- | --- |
| `disk()` | `public` |
| `directory()` | `uploads` |
| `maxSize($kilobytes)` | no limit |
| `image()` | accepts any file |
| `acceptedFileTypes(['application/pdf'])` | any type |
| `multiple()` | one file |

When an edit replaces or removes a file, the old one is deleted from the disk. The server refuses a path
that wasn't uploaded by the user in this session or already on the record.

> **Important:** the server checks `maxSize()` and `image()`. `acceptedFileTypes()` only limits what the
> browser offers, so don't rely on it to keep a type of file out.

## Repeaters and builders

A `Repeater` holds a list of items with the same fields:

```php
Repeater::make('specs')
    ->columns(2)
    ->schema([
        TextInput::make('key')->required(),
        TextInput::make('value')->required(),
    ])
    ->minItems(1)
    ->maxItems(10)
    ->itemLabel(':key')
    ->addActionLabel('Add a spec')
    ->cloneable()
```

`itemLabel()` titles each item with its values, and `table()` shows the items as the rows of a table.

A `Builder` holds a list of blocks, each with its own fields:

```php
use PolyPanel\Forms\Block;
use PolyPanel\Forms\Builder;

Builder::make('content')->blocks([
    Block::make('heading')->icon('document-text')->schema([
        TextInput::make('text')->required(),
    ]),
    Block::make('quote')->schema([
        Textarea::make('body'),
        TextInput::make('author'),
    ]),
])
```

## Rich text

`RichEditor` saves HTML. Before saving, the server removes every tag that isn't basic formatting, along
with event handlers and `javascript:` links.

## Showing fields conditionally

```php
Textarea::make('rejection_reason')
    ->required()
    ->visibleWhen('status', 'rejected'),

TextInput::make('discount_reason')->visibleWhenFilled('discount'),
```

`visibleWhen()` takes one value or an array of them, and `negate: true` turns either condition around. The
page reacts as the user types. The server checks the condition as well: a hidden field is neither
validated nor saved.

## Field permissions

Limit who sees and who changes a field, by [role](panels.md#roles):

```php
TextInput::make('salary')->numeric()->permissions(view: ['admin', 'hr'], edit: ['admin']),

Section::make('Private')->canViewRoles(['admin'])->schema([
    Textarea::make('notes'),
]),
```

`canViewRoles([...])` and `canEditRoles([...])` set one side each. An empty array means nobody.

The server enforces them:

- a field the user can't see is left out of forms, lists, view pages, exports, and global search, along
  with the table columns and filters that show it;
- a field the user can see but not edit is read-only, and a value sent for it is ignored;
- a new record gets the default of the fields its creator can't edit.

They cover the form's own fields. Values your code shows another way, such as a model accessor,
`globalSearchDetails()`, or a dashboard widget, are yours to protect.
