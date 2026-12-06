# View pages and infolists

Each record has a read-only view page at `/admin/{resource}/{id}`. A resource's `infolist`
describes it with entries, laid out with the same sections, grids and tabs as
[forms](forms.md#layouts):

```rust
fn infolist(&self, infolist: Infolist) -> Infolist {
    infolist.columns(3).schema([
        Section::make("Product").columns(2).column_span(2).schema([
            TextEntry::make("name"),
            TextEntry::make("sku").label("SKU").copyable(),
            TextEntry::make("category.name").label("Category").placeholder("Uncategorized"),
            TextEntry::make("status").colors([("draft", "gray"), ("published", "success")]),
            TextEntry::make("tags").list(),
        ]),
        Section::make("Pricing").column_span(1).schema([
            TextEntry::make("price").money("USD"),
            TextEntry::make("stock").numeric(0).suffix("in stock"),
            IconEntry::make("is_featured").label("Featured"),
        ]),
    ])
}
```

![View page](screenshots/view.png)

A resource without an infolist gets one mirrored from its form: each field becomes an entry, with
option labels in place of stored values. An image upload becomes an `ImageEntry`, and any other
upload a `FileEntry`. A rich editor shows its formatted text, and a [builder](forms.md#builder)
shows each block with its label, icon, and fields.

## Entries

| Entry | Shows |
| --- | --- |
| `TextEntry` | A value, formatted by the methods below |
| `IconEntry` | A boolean as a check or a cross |
| `ColorEntry` | A color swatch and its hex code |
| `KeyValueEntry` | A JSON object as a two-column table |
| `RepeatableEntry` | Each item of a JSON list, with the entry's own `.schema([..])` |
| `ImageEntry` | The image a [file upload](forms.md#file-uploads) stored; `.circular()`, `.size(px)`, `.disk(..)` |
| `FileEntry` | Links to the files a file upload stored; `.disk(..)` |
| `CodeEntry` | Code in a monospace block with a copy button; `.language("json")` indents JSON |

| Method | |
| --- | --- |
| `label`, `helper_text` | As on fields |
| `placeholder(text)` | Shown when the value is empty |
| `copyable()` | A button that copies the value |
| `limit(n)` | Cut text to `n` characters |
| `prefix`, `suffix` | Text around the value |
| `options([..])` | Show an option's label for its stored value |
| `badge()`, `colors([..])` | A badge, optionally colored by value |
| `date()`, `date_time()`, `money(..)`, `numeric(n)` | Formats |
| `boolean()` | Yes or no |
| `markdown()` | Render Markdown |
| `html()` | Render rich text, such as a [`RichEditor`](forms.md#rich-text)'s, keeping only formatting |
| `list()` | A JSON list as separate items |
| `relationship(table, title)` | Show each key's `title` from `table`, such as a many-to-many select's choices |

Infolists take the same [components that only show something](forms.md#showing-not-saving) as
forms: `Callout`, `Text`, `Html`, `Image`, and `EmptyState`, and the `Flex` layout.

## Relation tables in the infolist

A [relation manager](resources.md#relation-managers) shows under the view page. To show it
somewhere in the infolist instead, such as in a tab, put `RelationTable::make(relationship)`
there:

```rust
fn infolist(&self, infolist: Infolist) -> Infolist {
    infolist.schema([Tabs::make("Category").persist_tab_in_query_string().tabs([
        Tab::make("Details").schema([TextEntry::make("name"), TextEntry::make("slug")]),
        Tab::make("Products").schema([RelationTable::make("products")]),
    ])])
}
```

The table works as it does under the page, and the page doesn't show it twice.

Dotted names (`category.name`) read a [relationship](resources.md#relationships). Return `false`
from `can_view` to leave a resource without view pages.
