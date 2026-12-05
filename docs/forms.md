# Forms

A resource's `form` lays out the fields of its create and edit pages. The fields also decide the
validation rules and which columns are saved.

```rust
fn form(&self, form: Form) -> Form {
    form.columns(2).schema([
        TextInput::make("name").required().max_length(255),
        TextInput::make("sku").label("SKU").required().unique(),
        Select::make("category_id").label("Category").relationship("categories", "name"),
        TextInput::make("price").numeric().required().min_value(0.0).step(0.01).prefix("$"),
        Textarea::make("description").column_span_full(),
        Toggle::make("is_featured").label("Featured"),
    ])
}
```

![Edit page](screenshots/edit.png)

## Fields

| Field | Stores |
| --- | --- |
| `TextInput` | Text; `.email()`, `.password()` and `.numeric()` change the input and its rules |
| `Textarea` | Long text; `.rows(6)` sets its height |
| `MarkdownEditor` | Markdown text, with a preview |
| `Select` | One of `.options([("draft", "Draft")])`, or a related record's key with `.relationship(table, title_column)` |
| `Radio` | One of its options, as radio buttons |
| `CheckboxList` | Several of its options, as a JSON list |
| `Toggle`, `Checkbox` | A boolean |
| `DatePicker`, `DateTimePicker`, `TimePicker` | A date, a date and time, or a time |
| `ColorPicker` | A hex color |
| `TagsInput` | A JSON list of strings |
| `KeyValue` | A JSON object of string pairs |
| `Repeater` | A JSON list of objects, each with the repeater's own fields |
| `Hidden` | A value the user doesn't see, such as one set with `.default(..)` |
| `Placeholder` | Nothing: read-only text from `.content(..)` |

Every field takes:

| Method | |
| --- | --- |
| `label` | The label; by default the name as a headline (`published_at` → "Published At") |
| `helper_text` | Text under the field |
| `placeholder` | Placeholder text |
| `default` | The value on the create page |
| `prefix`, `suffix` | Text beside the input, such as `$` or `kg` |
| `column_span(n)`, `column_span_full()` | How many grid columns the field takes |
| `disabled()` | Shown but not editable, and never saved |
| `hidden_on_edit()` | Only on the create page |
| `inline()` | Radio buttons and checkboxes in a row |

## Validation

Tram builds the rules from the fields, and checks them on the server before saving:

| Method | Rule |
| --- | --- |
| `required()` | Must have a value |
| `min_length(n)`, `max_length(n)` | Text length |
| `min_value(x)`, `max_value(x)` | Numeric range |
| `min_items(n)`, `max_items(n)` | Items in a repeater, tags input, or checkbox list |
| `unique()` | No other row has the value; the record being edited is ignored |
| `options(..)`, `relationship(..)` | The value is one of the options |
| `.email()` | An email address |

Errors show under each field, including the fields inside each repeater item.

![Validation](screenshots/validation.png)

Passwords are hashed before saving, and a blank password on the edit page leaves the stored one
unchanged.

## Relationship selects

`Select::make("category_id").relationship("categories", "name")` lists the `categories` rows by
`name`, and stores the chosen `id`. Use `.relationship_key("uuid")` when the related key isn't
`id`, and `.string_keys()` when the keys aren't numbers.

## Repeaters

```rust
Repeater::make("variants")
    .columns(3)
    .add_action_label("Add variant")
    .max_items(20)
    .schema([
        TextInput::make("name").required(),
        TextInput::make("sku").label("SKU").required(),
        TextInput::make("price").numeric().prefix("$"),
    ])
```

## Layouts

The form is a grid of two columns by default; `form.columns(3)` changes that (from 1 to 4).
Layout components hold fields, and other layouts:

```rust
form.columns(3).schema([
    Section::make("Product")
        .description("What customers see in the catalog.")
        .columns(2)
        .column_span(2)
        .schema([TextInput::make("name"), TextInput::make("sku")]),
    Section::make("Publishing").collapsible().column_span(1).schema([
        Select::make("status").options([("draft", "Draft"), ("published", "Published")]),
    ]),
    Tabs::make("Details").column_span_full().tabs([
        Tab::make("Notes").schema([MarkdownEditor::make("notes")]),
        Tab::make("Attributes").schema([KeyValue::make("attributes")]),
    ]),
])
```

| Layout | |
| --- | --- |
| `Section::make(heading)` | A card with a heading and an optional `.description(..)`; `.collapsible()`, `.collapsed()` |
| `Grid::make(columns)` | Columns without a card |
| `Fieldset::make(label)` | A bordered group with a label |
| `Tabs::make(label).tabs([..])` | Tabs, each a `Tab::make(label).schema([..])` |

Sections and tabs take `.columns(n)` for the fields inside them.
