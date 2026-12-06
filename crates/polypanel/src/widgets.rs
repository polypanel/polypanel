//! Dashboard widgets.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db::{Condition, Value as DbValue, col};
use serde_json::{Map, Value, json};

use crate::auth::Viewer;
use crate::panel::Panel;
use crate::query::{self, ListRequest};
use crate::record::Record;
use crate::relationships::OptionsSource;
use crate::tables::{Column, FilterData, Table};

#[derive(Clone, Debug)]
enum Aggregate {
    Count,
    Sum(String),
    Avg(String),
}

/// The conditions a widget takes from the dashboard's filters.
type FilterFn = dyn Fn(&FilterData) -> Vec<Condition> + Send + Sync;

#[derive(Clone)]
struct Filtered(Arc<FilterFn>);

impl fmt::Debug for Filtered {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Filtered")
    }
}

/// The dashboard filters' values for a widget on `table`, and the conditions it takes from them.
fn conditions(filtered: Option<&Filtered>, filters: &Map<String, Value>, table: &str) -> Vec<Condition> {
    let Some(Filtered(filtered)) = filtered else {
        return Vec::new();
    };
    filtered(&FilterData {
        values: filters.clone(),
        table: table.to_owned(),
    })
}

/// `filtered` and `polling`, the same on every built-in widget.
macro_rules! widget_options {
    ($widget:ty) => {
        impl $widget {
            /// Narrow the widget by the dashboard's filters (see
            /// [`PanelBuilder::dashboard_filters`](crate::PanelBuilder::dashboard_filters)): the
            /// closure reads their values and returns conditions on the widget's table.
            ///
            /// ```ignore
            /// .filtered(|filters| {
            ///     let mut conditions = Vec::new();
            ///     if let Some(from) = filters.str("from") {
            ///         conditions.push(filters.column("created_at").ge(from.to_owned()));
            ///     }
            ///     conditions
            /// })
            /// ```
            #[must_use]
            pub fn filtered(
                mut self,
                filtered: impl Fn(&FilterData) -> Vec<Condition> + Send + Sync + 'static,
            ) -> Self {
                self.filtered = Some(Filtered(Arc::new(filtered)));
                self
            }

            /// Refresh the widget every `seconds` while the dashboard is open.
            #[must_use]
            pub fn polling(mut self, seconds: u64) -> Self {
                self.polling = (seconds > 0).then_some(seconds);
                self
            }
        }
    };
}

/// A stat card on the dashboard, computed from a table when the page loads.
#[derive(Clone, Debug)]
pub struct Stat {
    label: String,
    table: String,
    aggregate: Aggregate,
    condition: Option<Condition>,
    description: Option<String>,
    color: String,
    icon: Option<String>,
    prefix: Option<String>,
    filtered: Option<Filtered>,
    polling: Option<u64>,
}

widget_options!(Stat);

impl Stat {
    fn new(label: impl Into<String>, table: impl Into<String>, aggregate: Aggregate) -> Self {
        Self {
            label: label.into(),
            table: table.into(),
            aggregate,
            condition: None,
            description: None,
            color: "primary".into(),
            icon: None,
            prefix: None,
            filtered: None,
            polling: None,
        }
    }

    /// The number of rows in `table`.
    pub fn count(label: impl Into<String>, table: impl Into<String>) -> Self {
        Self::new(label, table, Aggregate::Count)
    }

    pub fn sum(label: impl Into<String>, table: impl Into<String>, column: impl Into<String>) -> Self {
        Self::new(label, table, Aggregate::Sum(column.into()))
    }

    pub fn avg(label: impl Into<String>, table: impl Into<String>, column: impl Into<String>) -> Self {
        Self::new(label, table, Aggregate::Avg(column.into()))
    }

    /// Only aggregate rows matching `condition`, as in `.filter(col("is_active").eq(true))`.
    #[must_use]
    pub fn filter(mut self, condition: Condition) -> Self {
        self.condition = Some(condition);
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// `primary`, `success`, `warning`, `danger`, `info`, or `gray`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = color.into();
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    pub(crate) async fn resolve(&self, filters: &Map<String, Value>) -> laravel::Result<Value> {
        let mut query = crate::record::table(&self.table);
        if let Some(condition) = &self.condition {
            query = query.filter(condition.clone());
        }
        for condition in conditions(self.filtered.as_ref(), filters, &self.table) {
            query = query.filter(condition);
        }
        let value = match &self.aggregate {
            Aggregate::Count => json!(query.count().await?),
            Aggregate::Sum(column) => aggregate(query.select((col(column.clone()).sum().alias("aggregate"),))).await?,
            Aggregate::Avg(column) => aggregate(query.select((col(column.clone()).avg().alias("aggregate"),))).await?,
        };
        Ok(json!({
            "label": self.label,
            "value": value,
            "description": self.description,
            "color": self.color,
            "icon": self.icon,
            "prefix": self.prefix,
        }))
    }
}

/// Read an aggregate whatever numeric type the database returns it as, such as an integer `SUM` on
/// SQLite or a `NUMERIC` one on PostgreSQL.
async fn aggregate(query: laravel::db::Builder) -> laravel::Result<Value> {
    let record = query.first::<Record>().await?.unwrap_or_default();
    let value = record.0.get("aggregate").cloned().unwrap_or(Value::Null);
    Ok(match value {
        Value::Null => json!(0),
        Value::String(text) => text.parse::<f64>().map_or(Value::String(text), |number| json!(number)),
        other => other,
    })
}

/// How wide a chart or table widget is on the dashboard's two-column grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Span {
    #[default]
    Half,
    Full,
}

impl Span {
    fn as_str(self) -> &'static str {
        match self {
            Self::Half => "half",
            Self::Full => "full",
        }
    }
}

/// A dashboard widget: a [`Stat`] card, a [`Chart`], or a [`TableWidget`]. Stats next to each
/// other share a row; charts and tables fill a two-column grid.
#[derive(Clone, Debug)]
pub enum Widget {
    Stat(Stat),
    Chart(Chart),
    Table(TableWidget),
    Custom(CustomWidget),
}

impl From<CustomWidget> for Widget {
    fn from(widget: CustomWidget) -> Self {
        Self::Custom(widget)
    }
}

impl From<Stat> for Widget {
    fn from(stat: Stat) -> Self {
        Self::Stat(stat)
    }
}

impl From<Chart> for Widget {
    fn from(chart: Chart) -> Self {
        Self::Chart(chart)
    }
}

impl From<TableWidget> for Widget {
    fn from(table: TableWidget) -> Self {
        Self::Table(table)
    }
}

impl Widget {
    /// The widget's JSON for the dashboard, with the dashboard's filter values, or `None` when
    /// `viewer` may not see it. `id` is its place on the dashboard, which polling asks for it by.
    pub(crate) async fn resolve(
        &self,
        id: usize,
        panel: &Panel,
        viewer: &Viewer,
        filters: &Map<String, Value>,
    ) -> laravel::Result<Option<Value>> {
        let (mut value, polling) = match self {
            Self::Stat(stat) => {
                let mut value = stat.resolve(filters).await?;
                value["type"] = json!("stat");
                (value, stat.polling)
            }
            Self::Chart(chart) => (chart.resolve(filters).await?, chart.polling),
            Self::Table(table) => match table.resolve(panel, viewer, filters).await? {
                Some(value) => (value, table.polling),
                None => return Ok(None),
            },
            Self::Custom(widget) => match widget.resolve(viewer, filters).await? {
                Some(value) => (value, widget.polling),
                None => return Ok(None),
            },
        };
        value["id"] = json!(id);
        value["polling"] = json!(polling);
        Ok(Some(value))
    }
}

/// The kind of chart to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartType {
    Bar,
    Line,
    Pie,
    Doughnut,
    /// A value per group on spokes around a center, joined into a shape.
    Radar,
    /// Slices of equal angle whose length shows each group's value.
    PolarArea,
    /// A point per row, placed by two columns.
    Scatter,
    /// A point per row, placed by two columns and sized by a third.
    Bubble,
}

impl ChartType {
    fn as_str(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Line => "line",
            Self::Pie => "pie",
            Self::Doughnut => "doughnut",
            Self::Radar => "radar",
            Self::PolarArea => "polar_area",
            Self::Scatter => "scatter",
            Self::Bubble => "bubble",
        }
    }

    /// Whether the chart shows a point per row rather than a value per group.
    fn plots_points(self) -> bool {
        matches!(self, Self::Scatter | Self::Bubble)
    }
}

/// The time buckets of a trend chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Day,
    Month,
}

#[derive(Clone, Debug)]
enum Grouping {
    /// One bucket per distinct value of a column.
    Column(String),
    /// One bucket per day or month of a date column, the last `count` of them.
    Trend { column: String, period: Period, count: u32 },
}

/// A chart computed from a table when the dashboard loads: rows grouped by a column's values or
/// by day or month, then counted, summed, or averaged.
///
/// ```ignore
/// Chart::bar("Products by status", "products").group_by("status");
/// Chart::line("New customers", "customers").per_day("created_at", 14);
/// Chart::doughnut("Stock by category", "products").group_by("category_id").sum("stock");
/// ```
#[derive(Clone, Debug)]
pub struct Chart {
    heading: String,
    description: Option<String>,
    kind: ChartType,
    table: String,
    grouping: Option<Grouping>,
    aggregate: Aggregate,
    condition: Option<Condition>,
    labels: Vec<(String, String)>,
    relationship: Option<OptionsSource>,
    color: String,
    span: Span,
    filtered: Option<Filtered>,
    polling: Option<u64>,
    points: Option<Box<Points>>,
}

/// Where a scatter or bubble chart's points come from.
#[derive(Clone, Debug)]
struct Points {
    x: String,
    y: String,
    radius: Option<String>,
    label: Option<String>,
    x_label: Option<String>,
    y_label: Option<String>,
    limit: u64,
}

widget_options!(Chart);

impl Chart {
    pub fn make(kind: ChartType, heading: impl Into<String>, table: impl Into<String>) -> Self {
        Self {
            heading: heading.into(),
            description: None,
            kind,
            table: table.into(),
            grouping: None,
            aggregate: Aggregate::Count,
            condition: None,
            labels: Vec::new(),
            relationship: None,
            color: "primary".into(),
            span: Span::Half,
            filtered: None,
            polling: None,
            points: None,
        }
    }

    pub fn radar(heading: impl Into<String>, table: impl Into<String>) -> Self {
        Self::make(ChartType::Radar, heading, table)
    }

    pub fn polar_area(heading: impl Into<String>, table: impl Into<String>) -> Self {
        Self::make(ChartType::PolarArea, heading, table)
    }

    /// A point per row: `Chart::scatter("Price and stock", "products").points("price", "stock")`.
    pub fn scatter(heading: impl Into<String>, table: impl Into<String>) -> Self {
        Self::make(ChartType::Scatter, heading, table)
    }

    /// A point per row, sized by [`radius`](Self::radius).
    pub fn bubble(heading: impl Into<String>, table: impl Into<String>) -> Self {
        Self::make(ChartType::Bubble, heading, table)
    }

    /// For a scatter or bubble chart: the columns that place each row's point, across and up.
    /// The axes are labeled with the column names unless [`axis_labels`](Self::axis_labels) says
    /// otherwise. Up to 500 rows are plotted; [`limit`](Self::limit) changes that.
    #[must_use]
    pub fn points(mut self, x: impl Into<String>, y: impl Into<String>) -> Self {
        let points = self.points.get_or_insert_with(|| {
            Box::new(Points {
                x: String::new(),
                y: String::new(),
                radius: None,
                label: None,
                x_label: None,
                y_label: None,
                limit: 500,
            })
        });
        points.x = x.into();
        points.y = y.into();
        self
    }

    /// For a bubble chart: the column that sizes each point.
    #[must_use]
    pub fn radius(mut self, column: impl Into<String>) -> Self {
        if let Some(points) = &mut self.points {
            points.radius = Some(column.into());
        }
        self
    }

    /// For a scatter or bubble chart: the column that names each point in its tooltip.
    #[must_use]
    pub fn point_label(mut self, column: impl Into<String>) -> Self {
        if let Some(points) = &mut self.points {
            points.label = Some(column.into());
        }
        self
    }

    /// For a scatter or bubble chart: the labels of the axes across and up.
    #[must_use]
    pub fn axis_labels(mut self, x: impl Into<String>, y: impl Into<String>) -> Self {
        if let Some(points) = &mut self.points {
            points.x_label = Some(x.into());
            points.y_label = Some(y.into());
        }
        self
    }

    /// For a scatter or bubble chart: the most rows plotted.
    #[must_use]
    pub fn limit(mut self, rows: u64) -> Self {
        if let Some(points) = &mut self.points {
            points.limit = rows.max(1);
        }
        self
    }

    pub fn bar(heading: impl Into<String>, table: impl Into<String>) -> Self {
        Self::make(ChartType::Bar, heading, table)
    }

    pub fn line(heading: impl Into<String>, table: impl Into<String>) -> Self {
        Self::make(ChartType::Line, heading, table)
    }

    pub fn pie(heading: impl Into<String>, table: impl Into<String>) -> Self {
        Self::make(ChartType::Pie, heading, table)
    }

    pub fn doughnut(heading: impl Into<String>, table: impl Into<String>) -> Self {
        Self::make(ChartType::Doughnut, heading, table)
    }

    /// One bar or slice per distinct value of `column`.
    #[must_use]
    pub fn group_by(mut self, column: impl Into<String>) -> Self {
        self.grouping = Some(Grouping::Column(column.into()));
        self
    }

    /// One point per day of the date column `column`, for the last `days` days, today included.
    #[must_use]
    pub fn per_day(mut self, column: impl Into<String>, days: u32) -> Self {
        self.grouping = Some(Grouping::Trend {
            column: column.into(),
            period: Period::Day,
            count: days.max(1),
        });
        self
    }

    /// One point per month of the date column `column`, for the last `months` months.
    #[must_use]
    pub fn per_month(mut self, column: impl Into<String>, months: u32) -> Self {
        self.grouping = Some(Grouping::Trend {
            column: column.into(),
            period: Period::Month,
            count: months.max(1),
        });
        self
    }

    /// Count the rows in each group (the default).
    #[must_use]
    pub fn count(mut self) -> Self {
        self.aggregate = Aggregate::Count;
        self
    }

    /// Add up `column` in each group.
    #[must_use]
    pub fn sum(mut self, column: impl Into<String>) -> Self {
        self.aggregate = Aggregate::Sum(column.into());
        self
    }

    /// Average `column` in each group.
    #[must_use]
    pub fn avg(mut self, column: impl Into<String>) -> Self {
        self.aggregate = Aggregate::Avg(column.into());
        self
    }

    /// Only chart rows matching `condition`.
    #[must_use]
    pub fn filter(mut self, condition: Condition) -> Self {
        self.condition = Some(condition);
        self
    }

    /// Labels for stored values, as a select's options; groups are shown in this order first.
    #[must_use]
    pub fn labels<V: Into<String>, L: Into<String>>(mut self, labels: impl IntoIterator<Item = (V, L)>) -> Self {
        self.labels = labels
            .into_iter()
            .map(|(value, label)| (value.into(), label.into()))
            .collect();
        self
    }

    /// Label groups of a foreign key with the related records' `title` column, as in
    /// `.group_by("category_id").relationship("categories", "name")`.
    #[must_use]
    pub fn relationship(mut self, table: impl Into<String>, title: impl Into<String>) -> Self {
        self.relationship = Some(OptionsSource::new(table, title));
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The bar or line color: `primary`, `success`, `warning`, `danger`, `info`, or `gray`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = color.into();
        self
    }

    /// Take the dashboard's full width instead of half.
    #[must_use]
    pub fn column_span_full(mut self) -> Self {
        self.span = Span::Full;
        self
    }

    pub(crate) async fn resolve(&self, filters: &Map<String, Value>) -> laravel::Result<Value> {
        if self.kind.plots_points() {
            return self.resolve_points(filters).await;
        }
        let group_column = match &self.grouping {
            Some(Grouping::Column(column) | Grouping::Trend { column, .. }) => Some(column.as_str()),
            None => None,
        };
        let value_column = match &self.aggregate {
            Aggregate::Count => None,
            Aggregate::Sum(column) | Aggregate::Avg(column) => Some(column.as_str()),
        };

        let mut selections: Vec<String> = Vec::new();
        selections.extend(group_column.map(|column| format!("{column} as polypanel_group")));
        selections.extend(value_column.map(|column| format!("{column} as polypanel_value")));
        if selections.is_empty() {
            selections.push("1 as polypanel_value".into());
        }

        let mut query = crate::record::table(&self.table).select(selections);
        if let Some(condition) = &self.condition {
            query = query.filter(condition.clone());
        }
        for condition in conditions(self.filtered.as_ref(), filters, &self.table) {
            query = query.filter(condition);
        }
        let buckets = match &self.grouping {
            Some(Grouping::Trend { column, period, count }) => {
                let (keys, start) = trend_buckets(*period, *count);
                query = query.filter(col(column.clone()).ge(DbValue::Timestamp(Some(start))));
                Some((keys, *period))
            }
            _ => None,
        };
        let rows = query.get::<Record>().await?;

        // Group the rows: (key, [values]) in first-seen order.
        let mut groups: Vec<(String, Vec<f64>)> = match &buckets {
            Some((keys, _)) => keys.iter().map(|key| (key.clone(), Vec::new())).collect(),
            None => self
                .labels
                .iter()
                .map(|(value, _)| (value.clone(), Vec::new()))
                .collect(),
        };
        for row in rows {
            let group = row.0.get("polypanel_group").map(group_key).unwrap_or_default();
            let group = match &buckets {
                Some((_, Period::Day)) => group.chars().take(10).collect(),
                Some((_, Period::Month)) => group.chars().take(7).collect(),
                None => group,
            };
            let value = match value_column {
                Some(_) => row.0.get("polypanel_value").and_then(number),
                None => Some(1.0),
            };
            // An average leaves out empty values, as SQL's AVG does; a sum counts them as zero.
            let value = match (&self.aggregate, value) {
                (Aggregate::Avg(_), None) => None,
                (_, value) => Some(value.unwrap_or(0.0)),
            };
            match groups.iter_mut().find(|(key, _)| *key == group) {
                Some((_, values)) => values.extend(value),
                None if buckets.is_none() => groups.push((group, value.into_iter().collect())),
                None => {}
            }
        }

        let data: Vec<f64> = groups
            .iter()
            .map(|(_, values)| match &self.aggregate {
                Aggregate::Count => values.len() as f64,
                Aggregate::Sum(_) => values.iter().sum(),
                Aggregate::Avg(_) if values.is_empty() => 0.0,
                Aggregate::Avg(_) => values.iter().sum::<f64>() / values.len() as f64,
            })
            .collect();
        let mut names = self.labels.clone();
        if let Some(source) = &self.relationship {
            names.extend(
                source
                    .load()
                    .await?
                    .into_iter()
                    .map(|option| (option.value, option.label)),
            );
        }
        let labels: Vec<String> = groups
            .iter()
            .map(|(key, _)| {
                names.iter().find(|(value, _)| value == key).map_or_else(
                    || if key.is_empty() { "—".to_owned() } else { key.clone() },
                    |(_, label)| label.clone(),
                )
            })
            .collect();

        Ok(json!({
            "type": "chart",
            "chartType": self.kind.as_str(),
            "heading": self.heading,
            "description": self.description,
            "color": self.color,
            "span": self.span.as_str(),
            "period": buckets.map(|(_, period)| match period {
                Period::Day => "day",
                Period::Month => "month",
            }),
            "labels": labels,
            "data": data,
        }))
    }
}

impl Chart {
    /// A scatter or bubble chart: a point per row, from the columns [`points`](Self::points)
    /// names. Rows missing a value are left out.
    async fn resolve_points(&self, filters: &Map<String, Value>) -> laravel::Result<Value> {
        let mut points = Vec::new();
        let mut axes = (String::new(), String::new());
        if let Some(spec) = &self.points {
            axes = (
                spec.x_label.clone().unwrap_or_else(|| crate::headline(&spec.x)),
                spec.y_label.clone().unwrap_or_else(|| crate::headline(&spec.y)),
            );
            let mut selections = vec![
                format!("{} as polypanel_x", spec.x),
                format!("{} as polypanel_y", spec.y),
            ];
            selections.extend(spec.radius.as_ref().map(|column| format!("{column} as polypanel_r")));
            selections.extend(spec.label.as_ref().map(|column| format!("{column} as polypanel_label")));
            let mut query = crate::record::table(&self.table).select(selections);
            if let Some(condition) = &self.condition {
                query = query.filter(condition.clone());
            }
            for condition in conditions(self.filtered.as_ref(), filters, &self.table) {
                query = query.filter(condition);
            }
            let rows = query.limit(spec.limit).get::<Record>().await?;
            for row in rows {
                let (Some(x), Some(y)) = (
                    row.0.get("polypanel_x").and_then(number),
                    row.0.get("polypanel_y").and_then(number),
                ) else {
                    continue;
                };
                let mut point = json!({ "x": x, "y": y });
                if spec.radius.is_some() {
                    point["r"] = json!(row.0.get("polypanel_r").and_then(number).unwrap_or(0.0));
                }
                if let Some(label) = row.0.get("polypanel_label").filter(|label| !label.is_null()) {
                    point["label"] = json!(group_key(label));
                }
                points.push(point);
            }
        }
        Ok(json!({
            "type": "chart",
            "chartType": self.kind.as_str(),
            "heading": self.heading,
            "description": self.description,
            "color": self.color,
            "span": self.span.as_str(),
            "period": Value::Null,
            "labels": [],
            "data": [],
            "points": points,
            "axes": { "x": axes.0, "y": axes.1 },
        }))
    }
}

/// The keys (`2026-12-04` or `2026-12`) of the last `count` days or months, oldest first, and the
/// moment the first one starts (or a little before it).
fn trend_buckets(period: Period, count: u32) -> (Vec<String>, laravel::time::Timestamp) {
    use laravel::time::{Dates, ToSpan};

    let now = laravel::now();
    let count = i64::from(count);
    let (format, step): (&str, fn(i64) -> laravel::time::Span) = match period {
        Period::Day => ("%Y-%m-%d", |n| n.days()),
        Period::Month => ("%Y-%m", |n| n.months()),
    };
    let keys = (0..count)
        .rev()
        .map(|back| now.minus(step(back)).format(format).to_string())
        .collect();
    // A whole period earlier than the oldest bucket's key: rows before it are dropped in Rust.
    let start = now.minus(step(count)).timestamp();
    (keys, start)
}

fn group_key(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse().ok(),
        Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
        _ => None,
    }
}

/// A short table of a resource's records on the dashboard, such as the latest orders. Rows link
/// to their view page, and the widget is hidden from viewers who may not list the resource.
///
/// ```ignore
/// TableWidget::make("Latest products", "products")
///     .columns([TextColumn::make("name"), TextColumn::make("price").money("USD")])
///     .sort("created_at", true)
///     .limit(5);
/// ```
#[derive(Clone, Debug)]
pub struct TableWidget {
    heading: String,
    resource: String,
    columns: Vec<Column>,
    sort: Option<(String, bool)>,
    limit: u64,
    condition: Option<Condition>,
    span: Span,
    filtered: Option<Filtered>,
    polling: Option<u64>,
}

widget_options!(TableWidget);

impl TableWidget {
    /// A table of the resource with the slug `resource`.
    pub fn make(heading: impl Into<String>, resource: impl Into<String>) -> Self {
        Self {
            heading: heading.into(),
            resource: resource.into(),
            columns: Vec::new(),
            sort: None,
            limit: 5,
            condition: None,
            span: Span::Full,
            filtered: None,
            polling: None,
        }
    }

    /// The columns to show; the resource's own table columns when left out.
    #[must_use]
    pub fn columns(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        self.columns = columns.into_iter().collect();
        self
    }

    #[must_use]
    pub fn sort(mut self, column: impl Into<String>, descending: bool) -> Self {
        self.sort = Some((column.into(), descending));
        self
    }

    /// How many rows to show (5 by default).
    #[must_use]
    pub fn limit(mut self, limit: u64) -> Self {
        self.limit = limit.max(1);
        self
    }

    /// Only show rows matching `condition`. Qualify columns (`products.status`) when the table
    /// shows related columns.
    #[must_use]
    pub fn filter(mut self, condition: Condition) -> Self {
        self.condition = Some(condition);
        self
    }

    /// Take half of the dashboard's width instead of all of it.
    #[must_use]
    pub fn column_span_half(mut self) -> Self {
        self.span = Span::Half;
        self
    }

    async fn resolve(
        &self,
        panel: &Panel,
        viewer: &Viewer,
        dashboard: &Map<String, Value>,
    ) -> laravel::Result<Option<Value>> {
        let Some(resource) = panel.resource(&self.resource) else {
            return Ok(None);
        };
        if !resource.can_view_any(viewer) {
            return Ok(None);
        }
        let mut table = resource.table(Table::make());
        if !self.columns.is_empty() {
            table.columns = self.columns.clone();
        }
        if let Some(sort) = &self.sort {
            table.default_sort = Some(sort.clone());
        }
        let filters = HashMap::new();
        let request = ListRequest {
            search: "",
            sort: None,
            filters: &filters,
            column_search: &filters,
            group: None,
        };
        let (mut builder, _) = query::build(resource.as_ref(), &table, &request);
        if let Some(condition) = &self.condition {
            builder = builder.filter(condition.clone());
        }
        for condition in conditions(self.filtered.as_ref(), dashboard, resource.model_table()) {
            builder = builder.filter(condition);
        }
        let rows = builder.limit(self.limit).get::<Record>().await?;

        let booleans: Vec<&str> = table
            .columns
            .iter()
            .filter(|column| column.is_boolean())
            .map(|column| column.name.as_str())
            .collect();
        let key = resource.primary_key();
        let base = panel.url(&[&resource.slug()]);
        let records: Vec<Value> = rows
            .into_iter()
            .map(|mut record| {
                query::rename(&mut record);
                crate::record::coerce_booleans(&mut record, booleans.iter().copied());
                if resource.can_view(viewer, &record.0)
                    && let Some(id) = record.0.get(key).map(group_key)
                {
                    record.0.insert("_url".to_owned(), json!(format!("{base}/{id}")));
                }
                Value::Object(record.0)
            })
            .collect();

        let schema = table.to_json().await?;
        Ok(Some(json!({
            "type": "table",
            "heading": self.heading,
            "span": self.span.as_str(),
            "url": base,
            "columns": schema["columns"],
            "records": records,
        })))
    }
}

type VisibleFn = dyn Fn(&Viewer) -> bool + Send + Sync;

type WidgetData = Arc<
    dyn Fn(WidgetContext) -> Pin<Box<dyn Future<Output = laravel::Result<Map<String, Value>>> + Send>> + Send + Sync,
>;

/// What a [`CustomWidget`]'s data closure gets: the dashboard's filters and who is looking.
pub struct WidgetContext {
    filters: FilterData,
    viewer: Viewer,
}

impl WidgetContext {
    /// The dashboard's filter values. `column` qualifies nothing here: name columns yourself.
    pub fn filters(&self) -> &FilterData {
        &self.filters
    }

    pub fn viewer(&self) -> &Viewer {
        &self.viewer
    }
}

/// A widget drawn by your own React component, registered with `registerWidget` (or a plugin's
/// `widgets`) under `component`:
///
/// ```ignore
/// CustomWidget::make("sales-goal")
///     .heading("Sales goal")
///     .prop("goal", 10)
///     .data(|context| async move {
///         let published = db::table("products").filter(col("status").eq("published")).count().await?;
///         Ok(Map::from_iter([("value".into(), json!(published))]))
///     })
///     .polling(15)
/// ```
///
/// The component gets the props, then whatever `data` returns, in `props`.
#[derive(Clone)]
pub struct CustomWidget {
    component: String,
    heading: Option<String>,
    props: Map<String, Value>,
    data: Option<WidgetData>,
    visible: Option<Arc<VisibleFn>>,
    span: Span,
    polling: Option<u64>,
}

impl fmt::Debug for CustomWidget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CustomWidget")
            .field("component", &self.component)
            .field("heading", &self.heading)
            .finish_non_exhaustive()
    }
}

impl CustomWidget {
    /// A widget drawn by the React component registered as `component`.
    pub fn make(component: impl Into<String>) -> Self {
        Self {
            component: component.into(),
            heading: None,
            props: Map::new(),
            data: None,
            visible: None,
            span: Span::Half,
            polling: None,
        }
    }

    /// A title the dashboard shows over the component.
    #[must_use]
    pub fn heading(mut self, heading: impl Into<String>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// A fixed setting for the component.
    #[must_use]
    pub fn prop(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.props.insert(key.into(), value.into());
        self
    }

    /// Load the component's data when the dashboard loads or the widget polls, with the
    /// dashboard's filters.
    #[must_use]
    pub fn data<F, Fut>(mut self, data: F) -> Self
    where
        F: Fn(WidgetContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<Map<String, Value>>> + Send + 'static,
    {
        self.data = Some(Arc::new(move |context| Box::pin(data(context))));
        self
    }

    /// Show the widget only to viewers for whom `visible` returns `true`.
    #[must_use]
    pub fn visible(mut self, visible: impl Fn(&Viewer) -> bool + Send + Sync + 'static) -> Self {
        self.visible = Some(Arc::new(visible));
        self
    }

    /// Take the dashboard's full width.
    #[must_use]
    pub fn column_span_full(mut self) -> Self {
        self.span = Span::Full;
        self
    }

    /// Refresh the widget's data every `seconds` while the dashboard is open.
    #[must_use]
    pub fn polling(mut self, seconds: u64) -> Self {
        self.polling = (seconds > 0).then_some(seconds);
        self
    }

    async fn resolve(&self, viewer: &Viewer, filters: &Map<String, Value>) -> laravel::Result<Option<Value>> {
        if self.visible.as_ref().is_some_and(|visible| !visible(viewer)) {
            return Ok(None);
        }
        let mut props = self.props.clone();
        if let Some(data) = &self.data {
            let context = WidgetContext {
                filters: FilterData {
                    values: filters.clone(),
                    table: String::new(),
                },
                viewer: viewer.clone(),
            };
            props.extend(data(context).await?);
        }
        Ok(Some(json!({
            "type": "custom",
            "component": self.component,
            "heading": self.heading,
            "span": self.span.as_str(),
            "props": props,
        })))
    }
}
