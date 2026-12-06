# Tables

A resource's `table` sets the list page's columns, filters, sorting, and actions.

```rust
fn table(&self, table: Table) -> Table {
    table
        .columns([
            TextColumn::make("name").searchable().sortable().description("sku"),
            TextColumn::make("category.name").label("Category").sortable(),
            TextColumn::make("price").money("USD").sortable(),
            TextColumn::make("status").colors([("draft", "gray"), ("published", "success")]),
            IconColumn::make("is_featured").label("Featured").boolean(),
            TextColumn::make("published_at").date().sortable().toggleable(),
        ])
        .filters([
            SelectFilter::make("status").options([("draft", "Draft"), ("published", "Published")]),
            SelectFilter::make("category_id").label("Category").relationship("categories", "name"),
            TernaryFilter::make("is_featured").label("Featured"),
        ])
        .default_sort("name", false)
}
```

![List page](screenshots/list.png)

## Columns

`TextColumn` shows a value; `IconColumn::make(..).boolean()` shows a check or a cross;
`ColorColumn` shows a swatch of the color a column holds, such as `#f59e0b`, beside its code.
`ImageColumn` shows the image a [file upload](forms.md#file-uploads) stored, or the first few of a
list. Dotted names read a [relationship](resources.md#relationships).

```rust
ImageColumn::make("image").circular()
ImageColumn::make("photos").size(64).disk("s3")
```

Image columns use the `public` disk unless you pick another with `disk(..)`. `size(px)` sets the
height. CSV exports leave image columns out.

| Method | |
| --- | --- |
| `label` | The heading |
| `searchable()` | The search box looks in this column |
| `sortable()` | Clicking the heading sorts by it |
| `toggleable()` | Users can hide the column from the columns menu |
| `description(column)` | Another column's value under this one |
| `limit(n)` | Cut text to `n` characters |
| `badge()` | Show the value as a badge |
| `colors([("published", "success")])` | A badge, colored by value |
| `money("USD")` | Currency |
| `numeric(decimals)` | A number |
| `date()`, `date_time()` | A formatted date |
| `since()` | A date or time as the time since it, "3 hours ago" or "in 2 days", in the panel's language; the full date shows on hover |
| `tooltip(text)` | Text shown when the pointer rests on a cell; `:value` is the cell's value |
| `alignment(Alignment::Center)`, `align_center()`, `align_end()` | Where the cells and heading sit; the end follows the reading direction |
| `group(label)` | A heading shared with the next columns of the same group |

### Column groups

Neighbouring columns with the same `group` sit under one heading, over their own:

```rust
TextColumn::make("price").money("USD").align_end().group("Inventory"),
TextInputColumn::make("stock").input_type("number").group("Inventory"),
```

Relative times use the browser's `Intl.RelativeTimeFormat` in the panel's language, so they need
no translations of your own. Times stored without a zone are read as UTC.

Searching and sorting only ever use the columns you marked, so URLs can't sort or search by other
columns.

### Editable columns

Four columns change the row right in the table, without opening the edit page:

```rust
use laravel::validation::Rule;

table.columns([
    ToggleColumn::make("is_featured").label("Featured"),
    SelectColumn::make("status")
        .options([("draft", "Draft"), ("published", "Published"), ("archived", "Archived")])
        .rules([Rule::required()]),
    SelectColumn::make("category_id").label("Category").relationship("categories", "name"),
    TextInputColumn::make("stock")
        .input_type("number")
        .rules([Rule::required(), Rule::min_value(0)]),
])
```

- `ToggleColumn` is a switch that saves `true` or `false` when clicked; `CheckboxColumn` does the
  same with a checkbox.
- `SelectColumn` saves the option picked. It only takes one of its `options`, or a key of the
  `relationship` table. Choosing "—" saves `null`, unless the rules require a value.
- `TextInputColumn` saves what's typed when the input loses focus or Enter is pressed; Escape
  puts the value back. `input_type("number")` saves numbers; `email`, `url`, `date`, and `color`
  work as in a form.

`rules([..])` takes [Laravel's validation rules](https://github.com/laravel/rust-framework/blob/0.x/docs/validation.md)
for the new value. A value that fails them isn't saved: the cell shows the message and goes back to
the value it had.

A row is editable when the resource's [`can_edit`](resources.md#authorization) allows it; other
rows show the value as text. The demo makes archived products read-only this way. The server checks
the policy too, saves only the one column, sets `updated_at`, and runs the `after_save` hook. It
doesn't run `mutate_before_save`, which expects the whole form. Summaries under the table refresh
after each save.

Editable columns can't use dotted names, and relation managers show their values as text.

## Filters

![Filters](screenshots/filters.png)

- `SelectFilter::make(column)` with `.options([..])` or `.relationship(table, title_column)`;
  `.multiple()` lets users tick several options, and rows match any of them
  (`filters[status]=draft,archived`).
- `TernaryFilter::make(column)` for booleans: all, yes, or no.
- A resource with [soft deletes](resources.md#soft-deletes) gets a "Trashed" filter.
- `DateFilter::make(column)` adds "From" and "Until" date fields. It keeps rows from the start of
  the first day to the end of the last one, and ignores anything that isn't a date.
- `Filter::make(name)` takes a form of its own and turns its values into conditions:

```rust
Filter::make("price")
    .form([
        TextInput::make("min").label("Minimum price").numeric().prefix("$"),
        TextInput::make("max").label("Maximum price").numeric().prefix("$"),
    ])
    .query(|data| {
        let mut conditions = Vec::new();
        if let Some(min) = data.number("min") {
            conditions.push(data.column("price").ge(min));
        }
        if let Some(max) = data.number("max") {
            conditions.push(data.column("price").le(max));
        }
        conditions
    }),
```

`FilterData` has `get(field)`, `str(field)`, `number(field)`, `is_empty()`, and `column(name)`,
which names a column of the resource's table. A form filter's values arrive in the URL as
`filters[price.min]=60`. Text and number fields wait for a pause in typing before the table
reloads.

### Query builder

`QueryBuilder::make(name)` lets users write their own rules, such as "price is more than 100 and
status is published, or stock is 0". Rules in a group must all match; a row shows when any group
matches.

```rust
QueryBuilder::make("rules").label("Advanced").constraints([
    TextConstraint::make("name"),
    NumberConstraint::make("price"),
    DateConstraint::make("published_at").label("Publish date"),
    BooleanConstraint::make("is_featured").label("Featured"),
    SelectConstraint::make("status").options(STATUSES),
    RelationshipConstraint::make("category_id", "categories", "name").label("Category"),
]),
```

| Constraint | Operators |
| --- | --- |
| `TextConstraint` | contains, does not contain, starts with, ends with, is, is not, is filled, is blank |
| `NumberConstraint` | equals, does not equal, more than, at least, less than, at most, filled, blank |
| `DateConstraint` | on, before, or after a day; filled; blank |
| `BooleanConstraint` | true, false |
| `SelectConstraint`, `RelationshipConstraint` | is any of, is none of, filled, blank |

`.column(name)` compares another column, such as `category.name`. The rules travel in the URL, and
in [kept state](#keeping-state-between-visits), as JSON in `filters[rules]`: a list of groups, each
a list of `{ "constraint", "operator", "value" }`. Every value is bound as a query parameter, never
written into the SQL. A rule with an unknown constraint or operator, or a value of the wrong
shape (a number that isn't one, a date that isn't `2026-12-31`), is left out. The rules show as one
chip, "Advanced: 2 rules".

### Searching one column

`searchable_individually()` gives a column a search box of its own under its heading, which looks
only in that column. The boxes and the table's search all have to match. They arrive as
`column_search[name]=mouse`; columns without a box ignore theirs.

### Active filters

The filters in use show as chips over the table, each with a button that removes it, and a "Clear
all" button. Select and yes/no filters read `Status: Published`. A form filter gets a chip per
filled field (`Published from 2026-11-01`, `Maximum price: 100`), unless `.indicate(|data| ..)`
returns its own labels, which then remove the whole filter.

Relation manager tables take form filters too, but don't show chips or group rows.

## Grouping

```rust
.groups([
    Group::make("category.name").label("Category").collapsible(),
    Group::make("status").options(STATUSES),
    Group::make("published_at").label("Publish date").date(),
])
```

A "Group by" menu over the table lists the groups, with a button that flips their order. Rows are
sorted by the group first, then by the table's sort, and a header row starts each group: `Status:
Published`. `options` labels the values, `date()` groups by day, `collapsible()` lets users fold a
group, and rows without a value share a "None" group. `default_group(column)` groups the table
before the user picks; the menu can still turn it off.

## Clickable rows

A row opens the record's view page, or its edit page when it has none, as the user is allowed.
Clicks on buttons, links, and inputs inside the row keep doing their own thing, and Ctrl or ⌘
opens a new tab. Send rows elsewhere with `record_url`, or turn the links off with
`without_record_urls()`:

```rust
table.record_url(|record| Some(format!("/admin/products?filters[category_id]={}", record["id"])))
```

## Empty state

An empty table shows a heading, a description, an icon, and a create button. Change them with
`empty_state_heading`, `empty_state_description`, `empty_state_icon`, and
`empty_state_actions([..])`, which run like [header actions](actions.md). When a search or filter
empties the table, it offers to clear them instead.

## Keeping state between visits

`persist_state()` keeps the table's search, filters, sort, grouping, and page for the browser
session: coming back to the list through the sidebar picks up where the user left off. A link with
its own query string still wins.

## Layout on small screens

A table is rows and columns, and scrolls sideways when they don't fit. On a phone, rows read better
as cards, each listing its columns with their labels:

```rust
use polypanel::prelude::*;

table
    .columns([..])
    // Rows and columns from `lg` (1024 pixels) up; a card for each row below that.
    .layout(Split::from(Breakpoint::Lg))
```

`Stack::make()` shows cards on every screen, and `content_grid([(Breakpoint::Md, 2),
(Breakpoint::Xl, 3)])` lays them out side by side: two from `md` up, three from `xl` (one to four).
A table with a content grid and no layout of its own gets `Stack::make()`. The breakpoints are
Tailwind's: `Sm` (640 pixels), `Md` (768), `Lg` (1024), and `Xl` (1280).

Cards keep what rows do: they open their record, show editable cells, and carry the row's
actions. A bar over them selects all and sorts by the sortable columns. Reordering rows uses the
table layout while it lasts.

`Column::visible_from(Breakpoint::Xl)` leaves a column out of the table on narrower screens, so
the columns that matter fit; cards still list it.

## Loading and polling

`defer_loading()` renders the page first and loads the rows right after, so a slow query doesn't
hold up the page: the rows and summaries come as an Inertia deferred prop, and the table shows
placeholder rows until they arrive. The query only runs for the request that asks for the rows.

`poll(30)` reloads the rows, their summaries, and the filter chips every 30 seconds, in the
background. The search, filters, page, and selection stay as they are, and polling pauses while
rows are being reordered.

## Sorting and pagination

| Method | |
| --- | --- |
| `default_sort(column, descending)` | The sort before the user picks one |
| `per_page(n)` | Rows per page (10 by default) |
| `per_page_options([10, 25, 50])` | The choices in the per-page menu |
| `striped()` | Alternate row backgrounds |

## Summaries

Columns can show summaries under the table, computed over every row the filters let through, not
only the current page:

```rust
TextColumn::make("price").money("USD").summarize(Summary::average()),
TextColumn::make("stock").numeric(0).summarize(Summary::sum().label("Total")),
```

`Summary::sum()`, `average()`, `min()`, `max()`, and `count()`. A summary uses its column's format.

## Export

`table.exportable()` adds an Export button that downloads the filtered rows as CSV, and an
"Export selected" bulk action. Values that look like spreadsheet formulas are escaped.

### Queued exports

A large table takes too long to export while the user waits. `queue_exports_over(rows)` exports
more rows than that in a queued job, and smaller exports, such as a few selected rows, still
download right away:

```rust
table.queue_exports_over(1000)
```

Clicking Export then keeps the user on the list, with a message that the export has started. The
job reads the rows 500 at a time, with the list's search, filters, and sort, writes the CSV file to
the default disk under `polypanel-exports/`, and sends a [database notification](notifications.md) with
a Download link. Only the user who asked for the export can download it, from
`GET /{panel}/exports/{id}/download`. `queue_exports_over(0)` queues every export.

Queued exports are remembered in an `exports` table. Write its migration and run it, turn on the
panel's `.database_notifications()`, and run a queue worker (`cargo run -- queue:work`) unless the
queue connection is `sync`:

```sh
cargo run -- polypanel:exports-table
cargo run -- migrate
```

A resource can't use the slug `exports`.

## Import

`table.importer(Importer::make().columns([..]))` adds an Import button that creates and updates
records from a CSV file, in a queued job. See [Importing records](imports.md).

## Reordering

`table.reorderable("sort_order")` adds a Reorder button that lets users drag rows into order. It
saves the new order to `sort_order`, puts new records at the end, and is guarded by the
resource's `can_reorder`. Pair it with `.default_sort("sort_order", false)`.

## Actions

Rows have View, Edit and Delete actions, as the [resource allows](resources.md#authorization),
and the table has a bulk delete action; `without_bulk_delete()` removes it. Add your own with
`.actions([..])`, `.bulk_actions([..])` and `.header_actions([..])`: see [Actions](actions.md).
