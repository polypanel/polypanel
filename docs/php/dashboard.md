# Dashboard widgets in PHP

The panel's home page shows its widgets: stats in a row, then charts and tables. Add them to the panel:

```php
use PolyPanel\Tables\TextColumn;
use PolyPanel\Widgets\Chart;
use PolyPanel\Widgets\Stat;
use PolyPanel\Widgets\TableWidget;

Panel::make('admin')->widgets([
    Stat::count('Products', 'products')->icon('shopping-bag'),
    Stat::sum('Stock', 'products', 'stock')->color('success'),
    Chart::bar('Products by status', 'products')->groupBy('status'),
    TableWidget::make('Latest products', Product::class)
        ->columns([
            TextColumn::make('name'),
            TextColumn::make('created_at')->since(),
        ])
        ->sort('created_at', descending: true),
])
```

## Stats

| Constructor | Value |
| --- | --- |
| `Stat::count($label, $table)` | the number of rows |
| `Stat::sum($label, $table, $column)` | the sum of a column |
| `Stat::avg($label, $table, $column)` | the average, to two decimals |
| `Stat::make($label, $value)` | a number, or a closure that returns one |

```php
Stat::make('Open orders', fn (): int => Order::where('status', 'open')->count())
    ->description('Waiting for shipping')
    ->icon('clock')
    ->color('warning')
```

`prefix('$')` puts text before the number.

> **Important:** `count`, `sum`, and `avg` read the whole table. They include soft-deleted rows. Use
> `Stat::make` with your own query when that matters. The same goes for charts and table widgets. In a
> [tenant panel](tenancy.md#dashboard-widgets), they only read the tenant's rows.

## Charts

`Chart::bar`, `line`, `pie`, `doughnut`, `radar`, and `polarArea` take a heading and a table. `groupBy()`
makes one point for each value of a column, and counts its rows; `sum()` and `avg()` add up another
column instead:

```php
Chart::doughnut('Stock by status', 'products')
    ->groupBy('status')
    ->sum('stock')
    ->labels(['draft' => 'Draft', 'published' => 'Published'])
```

For anything else, give the numbers yourself:

```php
Chart::line('Visits')->dataset(['Mon', 'Tue', 'Wed'], [120, 180, 150])

Chart::line('Orders this week')
    ->columnSpanFull()
    ->using(fn (): array => [
        'labels' => ['Mon', 'Tue'],
        'data' => [Order::whereDate('created_at', '2027-01-04')->count(), 8],
    ])
```

`description()`, `color()`, and `span('full')` change how a chart looks. It takes half the width unless
you make it full.

## Tables

`TableWidget::make($heading, $tableOrModel)` lists a few rows, with the [columns](tables.md#columns) of a
resource's table.

| Method | Default |
| --- | --- |
| `sort($column, descending: true)` | by `id` |
| `limit(10)` | 5 rows |
| `url('/admin/products')` | no link |
| `span('half')` | the full width |

The rows come straight from the database table, so columns of relationships such as `category.name`
don't work here.

## Refreshing

`polling(30)` reloads a widget every 30 seconds, on any kind of widget.
