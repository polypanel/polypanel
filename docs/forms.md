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
| `FileUpload` | A file's path on a storage disk, or a JSON list of paths with `.multiple()` |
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

## File uploads

```rust
FileUpload::make("image")
    .image()
    .directory("products")
    .max_size(2048)

FileUpload::make("attachments")
    .multiple()
    .accepted_file_types(["application/pdf"])
    .max_size(5120)
    .max_items(5)
```

| Method | |
| --- | --- |
| `disk(name)` | The storage disk; `public` by default |
| `directory(path)` | The folder on the disk |
| `image()` | Accept images only, and show previews |
| `multiple()` | Several files, saved as a JSON list of paths |
| `accepted_file_types([..])` | Content types (`application/pdf`), groups (`image/*`), or extensions (`.pdf`) |
| `max_size(kilobytes)` | The largest file |
| `max_items(n)` | The most files, with `multiple()` |

The browser uploads each file as soon as it's chosen, with a progress bar. The server checks the
type and size, stores the file, and the form saves its path. Files on the `public` disk get
public URLs. Files on a private disk get signed URLs that last an hour.

Saving is guarded in two ways:

- **Paths:** saving accepts a path only when the same session uploaded it, or when the record
  already holds it. A form can't point a record at someone else's file.
- **Replaced files:** when an edit removes or replaces a file, the old file is deleted.

Upload fields work in resource forms and in [relation manager](resources.md) forms. They don't
work yet inside repeaters or action modals. Deleting a record keeps its files.

## Reactive fields

Fields can react to each other while the user fills in the form.

### Showing and hiding fields

```rust
Select::make("status").options([("draft", "Draft"), ("published", "Published")]),
DatePicker::make("published_at").required().visible_when("status", "published"),
```

| Method | Shows the field while |
| --- | --- |
| `visible_when(field, value)` | `field` has `value`; a checkbox list matches when `value` is checked |
| `visible_when_in(field, [values])` | `field` has one of `values` |
| `visible_when_filled(field)` | `field` isn't blank, unchecked, or empty |
| `hidden_when(field, value)` | `field` doesn't have `value` |

The form updates as the user types, and the server applies the same conditions. A hidden field is
neither validated nor saved, so `required()` only applies while it shows. Layouts (sections, tabs,
fieldsets) take conditions too, and hide everything inside. Inside a repeater, a condition looks at
the fields of its own item:

```rust
Repeater::make("variants").schema([
    Toggle::make("on_sale"),
    TextInput::make("sale_price").numeric().required().visible_when("on_sale", true),
])
```

### Live fields

`after_state_updated` runs Rust on the server when a field changes, with the form's values. Fields
it sets change in the browser:

```rust
TextInput::make("name")
    .live_on_blur()
    .after_state_updated(|state| {
        if state.text("slug").is_none() {
            let slug = state.text("name").unwrap_or_default().to_lowercase().replace(' ', "-");
            state.set("slug", slug);
        }
    }),
TextInput::make("slug"),
```

| Method | Sends the form's values |
| --- | --- |
| `live()` | On each change; text inputs wait until the user stops typing |
| `live_on_blur()` | When the user leaves the field |
| `after_state_updated(hook)` | Makes the field `live()` unless it already is |

The hook gets a `FormState`: `get(field)`, `text(field)` and `number(field)` read values,
`set(field, value)` changes one, `old()` is the changed field's previous value, and
`is_creating()` tells the create page from the edit page. Live fields work at the top level of
create and edit forms.

### Dependent selects

A select can offer only the options of another field's value, as cities for a country:

```rust
Select::make("country").options([("EG", "Egypt"), ("SA", "Saudi Arabia")]),
Select::make("city")
    .depends_on("country")
    .options_when("EG", [("cairo", "Cairo"), ("alexandria", "Alexandria")])
    .options_when("SA", [("riyadh", "Riyadh"), ("jeddah", "Jeddah")]),
```

With a relationship, the related table's column named like the parent field holds each option's
parent; `depends_on_column` names another:

```rust
Select::make("subcategory_id")
    .relationship("subcategories", "name")
    .depends_on("category_id"),
```

When the parent changes, a selection that no longer fits is cleared. The server rejects an option
that belongs to another parent.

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
