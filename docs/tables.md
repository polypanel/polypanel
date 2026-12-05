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

`TextColumn` shows a value; `IconColumn::make(..).boolean()` shows a check or a cross.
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

Searching and sorting only ever use the columns you marked, so URLs can't sort or search by other
columns.

### Editable columns

Three columns change the row right in the table, without opening the edit page:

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

- `ToggleColumn` is a switch that saves `true` or `false` when clicked.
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

- `SelectFilter::make(column)` with `.options([..])` or `.relationship(table, title_column)`.
- `TernaryFilter::make(column)` for booleans: all, yes, or no.
- A resource with [soft deletes](resources.md#soft-deletes) gets a "Trashed" filter.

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

## Reordering

`table.reorderable("sort_order")` adds a Reorder button that lets users drag rows into order. It
saves the new order to `sort_order`, puts new records at the end, and is guarded by the
resource's `can_reorder`. Pair it with `.default_sort("sort_order", false)`.

## Actions

Rows have View, Edit and Delete actions, as the [resource allows](resources.md#authorization),
and the table has a bulk delete action; `without_bulk_delete()` removes it. Add your own with
`.actions([..])`, `.bulk_actions([..])` and `.header_actions([..])`: see [Actions](actions.md).
