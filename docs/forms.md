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
| `TextInput` | Text; `.email()`, `.password()` and `.numeric()` change the input and its rules; `.password().revealable()` adds a button that shows what was typed |
| `Textarea` | Long text; `.rows(6)` sets its height |
| `MarkdownEditor` | Markdown text, with a preview |
| `RichEditor` | Formatted text as HTML, cleaned on the server before it is saved |
| `Select` | One of `.options([("draft", "Draft")])`, or a related record's key with `.relationship(table, title_column)`; a JSON list with `.multiple()` |
| `TableSelect` | A related record's key (a JSON list with `.multiple()`), picked from a modal with a searchable, paginated table of `.table_columns([("sku", "SKU")])` |
| `MorphToSelect` | A row of one of several tables: [type, then row](#morph-to-selects), stored in `{name}_type` and `{name}_id` |
| `Radio` | One of its options, as radio buttons |
| `ToggleButtons` | One of its options, as a row of buttons with `.icons(..)` and `.colors(..)`; a JSON list with `.multiple()` |
| `CheckboxList` | Several of its options, as a JSON list |
| `Toggle`, `Checkbox` | A boolean |
| `DatePicker`, `DateTimePicker`, `TimePicker` | A date, a date and time, or a time |
| `ColorPicker` | A hex color |
| `Slider` | A number on a range, from `.min_value(..)` to `.max_value(..)` in `.step(..)`s (0 to 100 by 1 unless set) |
| `CodeEditor` | Code in a monospace editor with line numbers, where Tab indents; `.language("json")` takes only valid JSON |
| `OneTimeCodeInput` | A code of `.length(n)` digits (6 by default), a box per digit, filled from a paste or the phone's suggestion |
| `TagsInput` | A JSON list of strings |
| `KeyValue` | A JSON object of string pairs |
| `Repeater` | A JSON list of objects, each with the repeater's own fields |
| `Builder` | A JSON list of blocks, each one of the builder's kinds with its own fields |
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
| `prefix_icon`, `suffix_icon` | A Heroicons icon inside the input, at its start or end |
| `hint`, `hint_icon` | Text, an icon, or both beside the label, such as "Optional" |
| `column_span(n)`, `column_span_full()` | How many grid columns the field takes |
| `disabled()` | Shown but not editable, and never saved |
| `read_only()` | Shown in a read-only input users can select and copy; never saved, whatever a request sends |
| `autofocus()` | Focused when the form opens |
| `autocomplete(value)` | The input's `autocomplete` attribute: `email`, `tel`, `one-time-code`, `off`, … |
| `mask(pattern)` | [Shapes text as it's typed](#input-masks), and checks it on the server |
| `hidden_on_edit()` | Only on the create page |
| `inline()` | Radio buttons and checkboxes in a row |

### Input masks

`mask` shapes text as the user types: `9` takes a digit, `a` a letter, `*` either, and any other
character of the mask is typed for them. Eastern Arabic digits (٠١٢) count as digits.

```rust
TextInput::make("phone").mask("+99 999 999 9999").autocomplete("tel")
```

Typing `201001234567` shows `+20 100 123 4567`. The server checks that a filled value matches the
mask too, so a request that skips the browser can't save `0100 123 4567`; an empty value is
fine unless the field is `required()`.

### Morph-to selects

A `MorphToSelect` picks a row of any of its tables, as a coupon that applies to a product or a
whole category. Users pick the table, then the row; each table's rows come with the form.

```rust
MorphToSelect::make("target").types([
    MorphType::make("products").title_attribute("name"),
    MorphType::make("categories").title_attribute("name").label("Category"),
])
```

The value is `{ "type": "categories", "id": 2 }`: the table goes in `target_type` and the key in
`target_id`, and clearing the field empties both. The server checks that the type is one of the
field's tables and that the row exists. Inside a repeater item or builder block the object is
stored as it is, in the item's JSON.

### Table selects

A `TableSelect` is a relationship select whose rows are picked from a modal table, for rows that
need more than a name to tell apart:

```rust
TableSelect::make("gift_product_id")
    .relationship("products", "name")
    .table_columns([("sku", "SKU"), ("price", "Price"), ("stock", "Stock")])
```

The modal searches the title column on the server, ten rows a page, through the form's options
route (`GET .../options/{field}?table=1&search=&page=`). It is validated like any relationship
select: the key has to exist.

## Validation

PolyPanel builds the rules from the fields, and checks them on the server before saving:

| Method | Rule |
| --- | --- |
| `required()` | Must have a value |
| `min_length(n)`, `max_length(n)` | Text length |
| `min_value(x)`, `max_value(x)` | Numeric range |
| `min_items(n)`, `max_items(n)` | Items in a repeater, tags input, or checkbox list |
| `unique()` | No other row has the value; the record being edited is ignored |
| `options(..)`, `relationship(..)` | The value is one of the options; each value, for a `multiple()` select |
| `.email()` | An email address |

Errors show under each field, including the fields inside each repeater item.

![Validation](screenshots/validation.png)

Passwords are hashed before saving, and a blank password on the edit page leaves the stored one
unchanged. `.revealable()` gives a password field an eye button that shows and hides what was
typed.

## Relationship selects

`Select::make("category_id").relationship("categories", "name")` lists the `categories` rows by
`name`, and stores the chosen `id`. Use `.relationship_key("uuid")` when the related key isn't
`id`, and `.string_keys()` when the keys aren't numbers.

### Searching on the server

A relationship select sends no options with the page. It shows a combobox that searches the
related table as the user types, through `GET /{panel}/{resource}/options/{field}?search=..`, and
shows the first 50 matches. That keeps the page light when the related table is large.

| Method | |
| --- | --- |
| `searchable()` | A combobox that filters as the user types; static options are filtered in the browser |
| `preload()` | Send a relationship select's options with the page and filter them in the browser: for tables with a few hundred rows at most |
| `multiple()` | Several values, shown as chips, stored as a JSON list |

### Creating options

`create_option_form([..])` adds a "+" button beside a relationship select. It opens a modal with
those fields; saving creates the related row, and selects it:

```rust
Select::make("category_id")
    .relationship("categories", "name")
    .searchable()
    .create_option_form([
        TextInput::make("name").required().max_length(64),
        TextInput::make("slug").required().unique(),
    ])
```

The modal's fields are checked against the related table, so `unique()` looks there, and only
users the resource's `can_create` lets create records may save it.

### Many-to-many

`.pivot(table)` keeps a relationship select's choices in a pivot table instead of a column. The
select becomes `multiple()`:

```rust
Select::make("collections")
    .relationship("collections", "name")
    .pivot("collection_product")
    .preload()
```

Saving the form replaces the product's `collection_product` rows with one per chosen collection,
holding `product_id` and `collection_id`. The edit and view pages load them, and deleting a product
for good deletes them. By default each key column is the table's singular name and `_id`; name
others with `.pivot_keys("product_id", "collection_id")`.

To show them on the view page, label the keys with the related table:
`TextEntry::make("collections").list().relationship("collections", "name")`.

For the other side of the relationship, a [relation manager](resources.md#many-to-many) lists the
related records and attaches and detaches them.

### Has one

A layout's `.has_one(table)` saves its fields to a related row instead of the record's own
columns:

```rust
Tab::make("SEO").has_one("product_seo").schema([
    TextInput::make("url_handle").unique(),
    TextInput::make("meta_title").max_length(70),
    Textarea::make("meta_description").max_length(160),
])
```

The edit and view pages load the `product_seo` row whose `product_id` is the record's key. Saving
updates it, or creates it when the product has none, and deleting a product for good deletes it.
`unique()` checks the related table, ignoring the record's own row. Name another key column with
`.has_one_key("item_id")`.

The fields keep their own names in the form, so they can't share one with the record's columns.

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

| Method | |
| --- | --- |
| `add_action_label(text)` | The add button's text ("Add item" by default) |
| `min_items(n)`, `max_items(n)` | How many items it takes |
| `columns(n)` | The grid columns of each item |
| `item_label(template)` | Each item's title, with `:name` placeholders for its values, as `":name (:sku)"` |
| `cloneable()` | A button that copies an item, placed after it |
| `table()` | A table instead of cards: a row per item and a column per field |

```rust
Repeater::make("price_tiers")
    .table()
    .schema([
        TextInput::make("min_quantity").numeric().required().min_value(2.0),
        TextInput::make("price").numeric().required().prefix("$"),
    ])
```

Each item's fields are validated, and their errors are shown on the field in the item, such as
`price_tiers.1.price`.

## Rich text

`RichEditor` edits formatted text and stores it as HTML, in a `text` column:

```rust
RichEditor::make("body")
    .toolbar_buttons(["bold", "italic", "link", "bulletList"])
```

The toolbar has `bold`, `italic`, `underline`, `strike`, `link`, `h2`, `h3`, `blockquote`,
`bulletList`, `orderedList`, `codeBlock`, `undo`, and `redo`; `toolbar_buttons` keeps only the ones
you name, in that order.

The HTML is cleaned on the server before it is validated and saved, so a request sent by hand
can't store scripts either: only paragraphs, line breaks, bold, italic, underlined and struck text,
links (`http`, `https`, and `mailto`, with `rel="noopener noreferrer nofollow"`), `h2` and `h3`
headings, lists, quotes, and code are kept, and every attribute but a link's `href` is dropped. Text
with no words left in it, such as `<p><br></p>`, is saved as `null`, so `.required()` works as on
any field. The browser cleans it the same way again before it shows it, on view pages and in the
editor.

## Builder

A builder is a list of blocks of different kinds, each with its own fields, such as a page made of
headings, paragraphs, and calls to action. It is stored as JSON in a `text` column:

```rust
Builder::make("content").blocks([
    Block::make("heading").icon("bars-3").columns(2).schema([
        TextInput::make("text").required(),
        Select::make("level").options([("h2", "Large"), ("h3", "Small")]).default("h2"),
    ]),
    Block::make("paragraph")
        .icon("document-text")
        .schema([RichEditor::make("text").required()]),
    Block::make("call_to_action")
        .label("Call to action")
        .icon("link")
        .schema([
            TextInput::make("label").required(),
            TextInput::make("url").required().rule(Rule::url(["http", "https"])),
        ]),
])
```

Each item is saved as `{"type": "heading", "data": {"text": "…", "level": "h2"}}`, in the order the
user put them in. A new block starts with its fields' defaults. Like a repeater, the builder takes
`add_action_label`, `min_items`, and `max_items`.

Each block's fields are validated with their own rules, and errors are keyed by the item's place,
as `content.1.data.url`. An item of a type the builder doesn't have is refused with an error at
`content.1`. Fields a block doesn't have are dropped from its `data`, and rich text inside a block
is cleaned as above.

On view pages, rich text shows formatted, and a builder shows each block with its label, icon, and
fields.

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

Upload fields work everywhere a form does: resource forms, [relation manager](resources.md)
forms, [action](actions.md) modals, and inside repeater items and builder blocks:

```rust
Repeater::make("variants").schema([
    TextInput::make("name").required(),
    FileUpload::make("photo").image().directory("variants"),
])
```

Inside a repeater or a builder, each item keeps its file's path in its own values, and the same
guards apply: a path in any item must come from the session or the record, an item's error shows
under its own field (`variants.0.photo`), and removing an item deletes its file. In an action's
form, the action gets the stored path as its field's value. Deleting a record keeps its files.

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
`is_creating()` tells the create page from the edit page.

Live fields work in every form: create and edit pages, [simple resource](resources.md) modals,
relation manager forms, action modals, and inside repeater items and builder blocks. Inside an
item, the hook sees that item's fields, and `../` reaches the form around it:

```rust
Repeater::make("variants").schema([
    TextInput::make("name")
        .live_on_blur()
        .after_state_updated(|state| {
            // "KB-001" and "Red" make "KB-001-RED".
            if let (Some(name), Some(product)) = (state.text("name"), state.text("../sku")) {
                let sku = format!("{product}-{}", name.to_uppercase());
                state.set("sku", sku);
            }
        }),
    TextInput::make("sku"),
])
```

`set("../field", value)` changes a field of the form around the item, and each `../` climbs one
more level, from a repeater inside a repeater.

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
| `Flex::make().schema([..])` | Components side by side, sharing the row and wrapping on narrow screens |
| `Wizard::make().steps([..])` | A form in [steps](#wizards), each a `Step::make(label).schema([..])` |

Sections, tabs, and steps take `.columns(n)` for the fields inside them.

`Tabs::make(..).persist_tab_in_query_string()` keeps the open tab in the address, as
`?tab=attributes`, so reloading or sharing the link opens it again. Name the parameter with
`persist_tab_in_query_string_as("details")` when a page has more than one set of tabs.

### Showing, not saving

These components show something in a form or an infolist and hold no value: whatever a request
sends under their names is never validated or saved.

| Component | |
| --- | --- |
| `Callout::make(heading)` | A colored box with `.description(..)`, `.icon(..)`, and `.color(..)`: `info` (the default), `success`, `warning`, `danger`, `gray`, or `primary` |
| `Text::make(content)` | A line of text, with an optional `.color(..)` |
| `Html::make(html)` | HTML you write, cleaned with [ammonia](https://docs.rs/ammonia): scripts, event handlers, styles, and `javascript:` links are removed |
| `Image::make(url, alt)` | An image, 160 pixels high unless `.prop("height", px)` says otherwise |
| `EmptyState::make(heading)` | A heading with `.description(..)` and `.icon(..)`, for when there's nothing to show |

```rust
Section::make("Pricing").schema([
    Callout::make("Prices include tax")
        .description("Customers pay the price you set here, with nothing added at checkout."),
    TextInput::make("price").numeric().required(),
])
```

Headings, descriptions, text, and alternative text go through the panel's
[translations](panels.md#languages); HTML is shown as written.

## Wizards

A wizard splits a form into steps, shown one at a time:

```rust
fn form(&self, form: Form) -> Form {
    form.columns(1).schema([Wizard::make().steps([
        Step::make("Profile")
            .description("Who the customer is")
            .icon("user-circle")
            .columns(2)
            .schema([
                TextInput::make("name").required(),
                TextInput::make("email").email().required().unique(),
            ]),
        Step::make("Address").columns(2).schema([
            Select::make("country").options(COUNTRIES),
            TextInput::make("city"),
        ]),
    ])])
}
```

**Next** sends the form to the server, which checks the fields of the steps so far with their usual
rules, `unique()` and dependent selects included, and shows their errors without saving anything;
Enter in a field does the same. The form's submit button shows on the last step. Back, and the step
headers, go to steps already reached; `.skippable()` lets users go to any step. On edit pages every
step can be opened, since the record has been through them all. When saving fails on a field of
another step, that step opens.

A step takes `.description(..)`, `.icon(..)` (a [Heroicons](https://heroicons.com) outline name, as
in navigation), `.columns(n)`, and `visible_when(..)` like any layout. View pages show a wizard's
steps as sections, one under another.

The same wizard works in an [action](actions.md#steps)'s modal and in a relation manager's form.

To check the steps the browser sends the form as it would save it, to the same URL, with `_step`
set to the name of the step it is leaving (the step's label as a slug, such as `profile`). The
server validates the fields of the steps up to that one and answers `204 No Content`, or `422` with
the errors as JSON; a step the form doesn't have is a 404.
