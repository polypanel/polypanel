# Importing records

A table's importer adds an Import button to the list page. The user chooses a CSV file and matches
each field to one of the file's columns. A queued job then creates or updates a record for each
row, and keeps the rows it couldn't save. When it's done, the user gets a
[database notification](notifications.md) with the counts and a link to download the failed rows.

![Import](screenshots/import.png)

## Setting up

Imports remember their progress in two tables, `imports` and `failed_import_rows`. Write their
migration and run it:

```sh
cargo run -- polypanel:imports-table
cargo run -- migrate
```

The report reaches the user through the panel's bell, so turn on
`.database_notifications()` too.

The job runs on the application's queue. With `QUEUE_CONNECTION=sync` it runs before the upload's
response; with `database` or `redis`, run a worker:

```sh
cargo run -- queue:work
```

## The importer

```rust
use laravel::validation::Rule;
use polypanel::prelude::*;

fn table(&self, table: Table) -> Table {
    table.importer(
        Importer::make()
            .columns([
                ImportColumn::make("name").required().rules([Rule::max_length(255)]).example("Desk Lamp"),
                ImportColumn::make("sku").label("SKU").required().guess(["code"]).example("DL-010"),
                ImportColumn::make("category_id")
                    .label("Category")
                    .relationship("categories", "name")
                    .example("Accessories"),
                ImportColumn::make("price").numeric().required().rules([Rule::min_value(0)]),
                ImportColumn::make("stock").integer().guess(["quantity", "qty"]),
                ImportColumn::make("is_featured").label("Featured").boolean(),
            ])
            .update_existing("sku")
            .max_rows(5000),
    )
}
```

Users who can't create the resource's records don't see the button.

| `ImportColumn` method | |
| --- | --- |
| `make(name)` | The table column it fills |
| `label(text)` | Its name in the dialog and in error messages |
| `required()` | The file must have a column for it, and each row a value |
| `integer()`, `numeric()`, `boolean()` | Cast the text: `1,200` and `12.5` are numbers; `yes`, `no`, `true`, `false`, `1`, `0`, `y`, `n`, `on`, and `off` are booleans |
| `rules([..])` | [Validation rules](https://github.com/laravel/rust) for each row's value |
| `relationship(table, title)` | The file holds a related record's `title`, such as a category's name; the record's `id` is saved |
| `guess([..])` | More headers it matches, besides its name and label |
| `example(text)` | Its value in the example file |

| `Importer` method | |
| --- | --- |
| `columns([..])` | The columns it fills |
| `update_existing(column)` | Update the record with the same value in `column`, instead of creating another |
| `max_rows(n)` | Refuse files with more rows |
| `before_save(\|row\| ..)` | Change a row's values after they're validated and before they're saved |

Empty cells are `null`. A column that's not matched to the file is left out, so new records get its
database default and updated records keep their value.

## The dialog

The dialog reads the file's first row in the browser and matches each field to the header that
equals its name, its label (in English or the panel's language), or one of its guesses, ignoring
case, spaces, and underscores. The user can change each match, or choose "Don't import".

"Download example CSV" downloads a file with the columns' labels and a row of their examples, from
`GET /{panel}/{resource}/import/example`.

Before queuing the import, PolyPanel checks that the file is a `.csv` or `.txt` file of at most 10 MB
with at least one row and no more than `max_rows`, and that every required field is matched to one
of its headers. Errors show in the dialog.

## Rows

The job reads each row, casts its values, and validates them with the columns' rules. A row that
fails, or whose related record isn't found, is kept in `failed_import_rows` with the reason, as
"The Price must be a number.". The rest are saved, with `created_at` and `updated_at` for resources
that have timestamps. Resource lifecycle hooks don't run for imported rows; use `before_save`.

When every row has been read, the job deletes the uploaded file and notifies the user:

- **All :count rows were imported.**, or
- **:successful of :total rows were imported; :failed failed.**, with a "Download failed rows"
  link to `GET /{panel}/imports/{id}/failed-rows`.

The failed rows file has the file's matched columns as the user uploaded them, and an Error column.
Only the user who ran the import can download it. A resource can't use the slug `imports`.
