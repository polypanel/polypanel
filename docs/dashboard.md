# Dashboard

The panel's home page shows its widgets: stat cards in a row, then charts and tables.

```rust
Panel::make()
    .widgets([
        Stat::count("Products", "products").icon("shopping-bag").description("In the catalog"),
        Stat::sum("Units in stock", "products", "stock").color("info").icon("archive-box"),
    ])
    .widget(Chart::line("New customers", "customers").per_day("created_at", 14))
    .widget(Chart::doughnut("Products by status", "products").group_by("status"))
    .widget(
        TableWidget::make("Latest products", "products")
            .columns([TextColumn::make("name"), TextColumn::make("price").money("USD")])
            .sort("created_at", true)
            .limit(5),
    )
```

![Dashboard](screenshots/dashboard.png)

## Stats

`Stat::count(label, table)`, `Stat::sum(label, table, column)`, and `Stat::avg(label, table,
column)` show one number.

| Method | |
| --- | --- |
| `filter(condition)` | Only count rows matching it, as `.filter(col("status").eq("published"))` |
| `description(text)` | Text under the number |
| `icon(name)`, `color(color)` | The icon and its color |
| `prefix(text)` | Text before the number, such as `$` |

## Charts

`Chart::bar`, `Chart::line`, `Chart::pie`, and `Chart::doughnut` take a heading and a table, and
one way to group rows:

| Method | Groups |
| --- | --- |
| `group_by(column)` | One bar or slice per distinct value |
| `per_day(column, days)` | One point per day of a date column, for the last `days` days |
| `per_month(column, months)` | One point per month, for the last `months` months |

Each group counts its rows, or adds up a column with `.sum(column)`, or averages one with
`.avg(column)`.

| Method | |
| --- | --- |
| `filter(condition)` | Only chart rows matching it |
| `labels([("draft", "Draft")])` | Labels for stored values, in this order first |
| `relationship(table, title)` | Label a foreign key's groups with the related records: `.group_by("category_id").relationship("categories", "name")` |
| `description(text)` | Text under the heading |
| `color(color)` | The bars' or line's color |
| `column_span_full()` | Take the full width instead of half |

Charts show their values on hover. Pie and doughnut charts list each slice with its share.

## Table widgets

`TableWidget::make(heading, resource_slug)` shows a few of a resource's records, each linking to
its view page. It takes `columns([..])` like a [table](tables.md#columns), `sort(column,
descending)`, `limit(n)` (5 by default), `filter(condition)`, and `column_span_half()`. Viewers who
can't list the resource don't see it.
