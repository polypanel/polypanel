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

`Chart::bar`, `Chart::line`, `Chart::pie`, `Chart::doughnut`, `Chart::radar`, and
`Chart::polar_area` take a heading and a table, and one way to group rows:

| Method | Groups |
| --- | --- |
| `group_by(column)` | One bar or slice per distinct value |
| `per_day(column, days)` | One point per day of a date column, for the last `days` days |
| `per_month(column, months)` | One point per month, for the last `months` months |

Each group counts its rows, or adds up a column with `.sum(column)`, or averages one with
`.avg(column)`, leaving out empty values as SQL's `AVG` does.

| Method | |
| --- | --- |
| `filter(condition)` | Only chart rows matching it |
| `labels([("draft", "Draft")])` | Labels for stored values, in this order first |
| `relationship(table, title)` | Label a foreign key's groups with the related records: `.group_by("category_id").relationship("categories", "name")` |
| `description(text)` | Text under the heading |
| `color(color)` | The bars' or line's color |
| `column_span_full()` | Take the full width instead of half |

Charts show their values on hover. Pie and doughnut charts list each slice with its share. A radar
chart joins each group's value on spokes around a center, and a polar area chart gives each group
an equal slice, as long as its value.

### Scatter and bubble charts

`Chart::scatter` and `Chart::bubble` show a point per row instead of a value per group:

```rust
Chart::bubble("Price, stock, and rating", "products")
    .points("price", "stock")    // across, and up
    .radius("rating")            // a bubble's size
    .point_label("name")         // in each point's tooltip
    .axis_labels("Price", "Stock")
```

The axes are labeled with the column names unless `axis_labels` says otherwise. Rows without both
values are left out, and up to 500 rows are plotted: `.limit(rows)` changes that. They take
`filter`, `filtered`, `polling`, `color`, and `description` like the other charts.

In right-to-left languages, charts mirror: the value axis is on the right, bars, trends, and the
axis across run from right to left, and radar and polar area charts go anticlockwise.

## Table widgets

`TableWidget::make(heading, resource_slug)` shows a few of a resource's records, each linking to
its view page. It takes `columns([..])` like a [table](tables.md#columns), `sort(column,
descending)`, `limit(n)` (5 by default), `filter(condition)`, `filtered(..)` and `polling(..)`
(below), and `column_span_half()`. Viewers who can't list the resource don't see it.

## Filters

`dashboard_filters([..])` adds a form above the widgets. Its values are kept in the URL
(`?filters[status]=draft`), and every widget that takes them with `.filtered(..)` reloads when they
change:

```rust
Panel::make()
    .dashboard_filters([
        DatePicker::make("from").label("Created from"),
        DatePicker::make("until").label("Created until"),
        Select::make("status").label("Product status").options(STATUSES),
    ])
    .widget(Stat::count("Products", "products").filtered(product_filters))
    .widget(Chart::line("New customers", "customers").per_day("created_at", 14).filtered(created_between))

fn created_between(filters: &FilterData) -> Vec<Condition> {
    let mut conditions = Vec::new();
    if let Some(from) = filters.str("from") {
        conditions.push(filters.column("created_at").ge(from.to_owned()));
    }
    if let Some(until) = filters.str("until") {
        conditions.push(filters.column("created_at").le(format!("{until}T23:59:59.999999")));
    }
    conditions
}
```

`.filtered(..)` works on stats, charts, and table widgets. It receives the same `FilterData` a
[table filter's form](tables.md) does, and returns conditions to add to the widget's
query. A widget without it ignores the filters. Fields can be any form field; values the form
doesn't have are ignored.

## Polling

`.polling(seconds)` reloads one widget on its own while the page is visible, with the dashboard's
current filters:

```rust
Stat::count("Customers", "customers").polling(10)
```

Each widget loads from `GET /{panel}/widgets/{index}`, its place in the dashboard, counting from 0.
The route answers with the widget's JSON, or 404 for a widget the viewer can't see.

## Custom widgets

A `CustomWidget` renders a React component the application or a [plugin](plugins.md#widgets)
registers, with props from Rust. `data` loads more props on every page load and poll:

```rust
CustomWidget::make("publishing-goal")
    .heading("Publishing goal")
    .prop("goal", 10)
    .data(|context| async move {
        let published = laravel::db::table("products")
            .filter(col("status").eq("published"))
            .count()
            .await?;
        Ok(serde_json::Map::from_iter([("published".to_owned(), published.into())]))
    })
    .polling(15)
```

`context.filters()` holds the dashboard's filters and `context.viewer()` the user. `visible(|viewer|
..)` hides the widget from some users, and `column_span_full()` takes the full width.

On the React side, register the component under the same name:

```tsx
import { type CustomWidgetProps, registerWidget } from '@polypanel/react';

function PublishingGoal({ heading, props, filters }: CustomWidgetProps) {
    // `props` holds `goal` and `published`; `filters` the dashboard's filter values.
}

registerWidget('publishing-goal', PublishingGoal);
```
