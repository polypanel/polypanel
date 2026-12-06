//! Table columns and filters for a resource's list page.

use std::sync::Arc;

use laravel::db::{Condition, Expr, col};
use laravel::validation::Rule;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::actions::{self, Action, ActionGroup, ActionScope};
use crate::forms::{DatePicker, Field, Form, SelectOption, options};
use crate::relationships::OptionsSource;

/// How the React table formats a column's value.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ColumnFormat {
    Text,
    Boolean,
    Badge {
        colors: Vec<(String, String)>,
    },
    Date,
    DateTime,
    Money {
        currency: String,
    },
    Number {
        decimals: u8,
    },
    /// An uploaded image, from the path the column holds (the first, for a list of paths).
    Image {
        #[serde(skip)]
        disk: String,
        circular: bool,
        /// The height in pixels.
        size: u32,
    },
    /// Drawn by a React component registered under `component` with `registerColumn`.
    Custom {
        component: String,
    },
    /// A switch that saves the row's value when clicked.
    Toggle,
    /// A checkbox that saves the row's value when clicked.
    Checkbox,
    /// A swatch of the color the column holds, such as `#f59e0b`, and its code.
    Color,
    /// A select that saves the row's value when changed.
    Select {
        options: Vec<SelectOption>,
    },
    /// An input that saves the row's value when it loses focus or Enter is pressed.
    TextInput {
        input_type: String,
    },
}

/// What a column summary computes over the filtered rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummaryKind {
    Sum,
    Average,
    Min,
    Max,
    /// The number of rows with a value in the column.
    Count,
}

impl SummaryKind {
    pub(crate) fn apply(self, expr: laravel::db::Expr) -> laravel::db::Expr {
        match self {
            Self::Sum => expr.sum(),
            Self::Average => expr.avg(),
            Self::Min => expr.min(),
            Self::Max => expr.max(),
            Self::Count => expr.count(),
        }
    }
}

/// A summary shown under a column, such as the sum of prices.
#[derive(Clone, Debug)]
pub struct Summary {
    pub(crate) kind: SummaryKind,
    label: Option<String>,
}

impl Summary {
    pub fn sum() -> Self {
        Self::new(SummaryKind::Sum)
    }

    pub fn average() -> Self {
        Self::new(SummaryKind::Average)
    }

    pub fn min() -> Self {
        Self::new(SummaryKind::Min)
    }

    pub fn max() -> Self {
        Self::new(SummaryKind::Max)
    }

    pub fn count() -> Self {
        Self::new(SummaryKind::Count)
    }

    fn new(kind: SummaryKind) -> Self {
        Self { kind, label: None }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub(crate) fn resolved_label(&self) -> String {
        self.label.clone().unwrap_or_else(|| {
            match self.kind {
                SummaryKind::Sum => "Sum",
                SummaryKind::Average => "Average",
                SummaryKind::Min => "Min",
                SummaryKind::Max => "Max",
                SummaryKind::Count => "Count",
            }
            .to_owned()
        })
    }
}

/// A table column. Build one with [`TextColumn::make`] or [`IconColumn::make`].
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub(crate) name: String,
    label: Option<String>,
    pub(crate) sortable: bool,
    pub(crate) searchable: bool,
    format: ColumnFormat,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<usize>,
    toggleable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    /// Settings for a custom column's component.
    #[serde(skip_serializing_if = "Map::is_empty")]
    props: Map<String, Value>,
    #[serde(skip)]
    pub(crate) summaries: Vec<Summary>,
    /// The rules an editable column's new value must pass.
    #[serde(skip)]
    pub(crate) rules: Vec<Rule>,
    /// Where an editable select's options come from, instead of a fixed list.
    #[serde(skip)]
    relationship: Option<OptionsSource>,
    /// Text shown when the pointer rests on a cell.
    #[serde(skip_serializing_if = "Option::is_none")]
    tooltip: Option<String>,
    /// Where the cells and heading sit across the column.
    #[serde(skip_serializing_if = "Option::is_none")]
    alignment: Option<Alignment>,
    /// A date shown as the time since it, such as "3 hours ago", in the panel's language.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    since: bool,
    /// The heading over this column and the next ones with the same group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<String>,
    /// A search box of its own, under the column's heading.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) searchable_individually: bool,
    /// The screen width the column starts showing at, in the table layout.
    #[serde(skip_serializing_if = "Option::is_none")]
    visible_from: Option<Breakpoint>,
}

/// Where a column's cells and heading sit: at the start (the default), the center, or the end,
/// which follow the reading direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Alignment {
    Start,
    Center,
    End,
}

impl Column {
    fn new(name: impl Into<String>, format: ColumnFormat) -> Self {
        Self {
            name: name.into(),
            label: None,
            sortable: false,
            searchable: false,
            format,
            limit: None,
            toggleable: false,
            description: None,
            props: Map::new(),
            summaries: Vec::new(),
            rules: Vec::new(),
            relationship: None,
            tooltip: None,
            alignment: None,
            since: false,
            group: None,
            searchable_individually: false,
            visible_from: None,
        }
    }

    /// Whether the column saves values typed or picked in the table: a [`ToggleColumn`],
    /// [`CheckboxColumn`], [`SelectColumn`], or [`TextInputColumn`].
    pub fn is_editable(&self) -> bool {
        matches!(
            self.format,
            ColumnFormat::Toggle
                | ColumnFormat::Checkbox
                | ColumnFormat::Select { .. }
                | ColumnFormat::TextInput { .. }
        )
    }

    /// Text shown when the pointer rests on a cell, such as what an icon means. `:value` is the
    /// cell's value.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Where the column's cells and heading sit across it, as `.alignment(Alignment::End)` for
    /// amounts.
    #[must_use]
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// Center the column's cells and heading.
    #[must_use]
    pub fn align_center(self) -> Self {
        self.alignment(Alignment::Center)
    }

    /// Put the column's cells and heading at the end of the column: the right, or the left in
    /// right-to-left languages.
    #[must_use]
    pub fn align_end(self) -> Self {
        self.alignment(Alignment::End)
    }

    /// Show a date or time as the time since it, such as "3 hours ago" or "in 2 days", in the
    /// panel's language; the full date shows when the pointer rests on it.
    #[must_use]
    pub fn since(mut self) -> Self {
        self.since = true;
        if !matches!(self.format, ColumnFormat::Date | ColumnFormat::DateTime) {
            self.format = ColumnFormat::DateTime;
        }
        self
    }

    /// Put the column under a heading shared with the columns next to it that have the same
    /// group, as `.group("Pricing")` on the price and stock columns.
    #[must_use]
    pub fn group(mut self, label: impl Into<String>) -> Self {
        self.group = Some(label.into());
        self
    }

    pub(crate) fn format(&self) -> &ColumnFormat {
        &self.format
    }

    /// The rules an editable column's new value must pass, as
    /// `.rules([Rule::required(), Rule::max_length(120)])`. A [`SelectColumn`] already checks
    /// that the value is one of its options.
    #[must_use]
    pub fn rules(mut self, rules: impl IntoIterator<Item = Rule>) -> Self {
        self.rules.extend(rules);
        self
    }

    /// The options of a [`SelectColumn`], as `[("draft", "Draft"), ("published", "Published")]`.
    #[must_use]
    pub fn options<V: Into<String>, L: Into<String>>(mut self, list: impl IntoIterator<Item = (V, L)>) -> Self {
        if let ColumnFormat::Select { options: existing } = &mut self.format {
            *existing = options(list);
        }
        self
    }

    /// Load a [`SelectColumn`]'s options from another table, as
    /// `SelectColumn::make("category_id").relationship("categories", "name")`.
    #[must_use]
    pub fn relationship(mut self, table: impl Into<String>, title: impl Into<String>) -> Self {
        self.relationship = Some(OptionsSource::new(table, title));
        self
    }

    /// The HTML input type of a [`TextInputColumn`]: `text` by default, or `number`, `email`,
    /// `url`, `date`, or `color`. A `number` column saves numbers.
    #[must_use]
    pub fn input_type(mut self, kind: impl Into<String>) -> Self {
        if let ColumnFormat::TextInput { input_type } = &mut self.format {
            *input_type = kind.into();
        }
        self
    }

    /// An editable select's options, loaded from its relationship when it has one.
    pub(crate) async fn select_options(&self) -> laravel::Result<Option<Vec<SelectOption>>> {
        match (&self.format, &self.relationship) {
            (ColumnFormat::Select { .. }, Some(source)) => Ok(Some(source.load().await?)),
            (ColumnFormat::Select { options }, None) => Ok(Some(options.clone())),
            _ => Ok(None),
        }
    }

    /// Whether an editable select's options are the integer keys of another table.
    pub(crate) fn has_numeric_options(&self) -> bool {
        self.relationship.as_ref().is_some_and(|source| source.numeric_keys)
    }

    /// The rule that an editable select's value is one of its options.
    pub(crate) fn option_rule(&self, options: &[SelectOption]) -> Rule {
        match &self.relationship {
            Some(source) => source.exists_rule(),
            None => Rule::one_of(options.iter().map(|option| option.value.clone())),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The storage disk an [`ImageColumn`] reads from: `public` by default.
    #[must_use]
    pub fn disk(mut self, name: impl Into<String>) -> Self {
        if let ColumnFormat::Image { disk, .. } = &mut self.format {
            *disk = name.into();
        }
        self
    }

    /// Show an [`ImageColumn`] as a circle, as for avatars.
    #[must_use]
    pub fn circular(mut self) -> Self {
        if let ColumnFormat::Image { circular, .. } = &mut self.format {
            *circular = true;
        }
        self
    }

    /// The height of an [`ImageColumn`], in pixels.
    #[must_use]
    pub fn size(mut self, pixels: u32) -> Self {
        if let ColumnFormat::Image { size, .. } = &mut self.format {
            *size = pixels;
        }
        self
    }

    /// The storage disk of an image column.
    pub(crate) fn image_disk(&self) -> Option<&str> {
        match &self.format {
            ColumnFormat::Image { disk, .. } => Some(disk),
            _ => None,
        }
    }

    /// Pass a setting to a [`CustomColumn`]'s component, as `.prop("max", 5)`.
    #[must_use]
    pub fn prop(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.props.insert(key.into(), value.into());
        self
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    /// Give the column a search box of its own, under its heading, that looks only in this
    /// column. It works alongside the table's search, and both have to match.
    #[must_use]
    pub fn searchable_individually(mut self) -> Self {
        self.searchable_individually = true;
        self
    }

    /// Leave the column out of the table on screens narrower than `breakpoint`, so the columns
    /// that matter most fit on a phone. Rows shown as cards still list it.
    #[must_use]
    pub fn visible_from(mut self, breakpoint: Breakpoint) -> Self {
        self.visible_from = Some(breakpoint);
        self
    }

    /// Let users hide the column from the table's column picker.
    #[must_use]
    pub fn toggleable(mut self) -> Self {
        self.toggleable = true;
        self
    }

    /// Shorten long text to `characters`, with an ellipsis.
    #[must_use]
    pub fn limit(mut self, characters: usize) -> Self {
        self.limit = Some(characters);
        self
    }

    /// Show another column's value in smaller text under this one.
    #[must_use]
    pub fn description(mut self, column: impl Into<String>) -> Self {
        self.description = Some(column.into());
        self
    }

    /// Show `summary` of the column's values, over every filtered row, under the table. Call it
    /// again to show more than one, as in `.summarize(Summary::sum()).summarize(Summary::average())`.
    #[must_use]
    pub fn summarize(mut self, summary: Summary) -> Self {
        self.summaries.push(summary);
        self
    }

    #[must_use]
    pub fn badge(mut self) -> Self {
        self.format = ColumnFormat::Badge { colors: Vec::new() };
        self
    }

    /// Color badges by value, as in `.colors([("draft", "gray"), ("published", "success")])`.
    #[must_use]
    pub fn colors<V: Into<String>, C: Into<String>>(mut self, colors: impl IntoIterator<Item = (V, C)>) -> Self {
        self.format = ColumnFormat::Badge {
            colors: colors
                .into_iter()
                .map(|(value, color)| (value.into(), color.into()))
                .collect(),
        };
        self
    }

    #[must_use]
    pub fn date(mut self) -> Self {
        self.format = ColumnFormat::Date;
        self
    }

    #[must_use]
    pub fn date_time(mut self) -> Self {
        self.format = ColumnFormat::DateTime;
        self
    }

    #[must_use]
    pub fn money(mut self, currency: impl Into<String>) -> Self {
        self.format = ColumnFormat::Money {
            currency: currency.into(),
        };
        self
    }

    #[must_use]
    pub fn numeric(mut self, decimals: u8) -> Self {
        self.format = ColumnFormat::Number { decimals };
        self
    }

    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.format = ColumnFormat::Boolean;
        self
    }

    pub(crate) fn is_boolean(&self) -> bool {
        matches!(
            self.format,
            ColumnFormat::Boolean | ColumnFormat::Toggle | ColumnFormat::Checkbox
        )
    }

    pub(crate) fn resolved_label(&self) -> String {
        self.label.clone().unwrap_or_else(|| crate::headline(&self.name))
    }

    pub(crate) fn extra_columns(&self) -> impl Iterator<Item = &str> {
        self.description.as_deref().into_iter()
    }
}

pub struct TextColumn;

impl TextColumn {
    pub fn make(name: impl Into<String>) -> Column {
        Column::new(name, ColumnFormat::Text)
    }
}

/// Shows an uploaded image from the path the column holds, as `ImageColumn::make("image")`.
pub struct ImageColumn;

impl ImageColumn {
    pub fn make(name: impl Into<String>) -> Column {
        Column::new(
            name,
            ColumnFormat::Image {
                disk: "public".to_owned(),
                circular: false,
                size: 40,
            },
        )
    }
}

/// Shows a value with your own React component, registered in the browser under `component`
/// with `registerColumn` (or a plugin's `columns`): `CustomColumn::make("rating", "star-rating")`.
pub struct CustomColumn;

impl CustomColumn {
    pub fn make(name: impl Into<String>, component: impl Into<String>) -> Column {
        Column::new(
            name,
            ColumnFormat::Custom {
                component: component.into(),
            },
        )
    }
}

/// A switch that saves `true` or `false` to the row when clicked: `ToggleColumn::make("is_featured")`.
pub struct ToggleColumn;

impl ToggleColumn {
    pub fn make(name: impl Into<String>) -> Column {
        Column::new(name, ColumnFormat::Toggle)
    }
}

/// A checkbox that saves `true` or `false` to the row when clicked: `CheckboxColumn::make("is_active")`.
pub struct CheckboxColumn;

impl CheckboxColumn {
    pub fn make(name: impl Into<String>) -> Column {
        Column::new(name, ColumnFormat::Checkbox)
    }
}

/// A swatch of the color a column holds, such as `#f59e0b`, beside its code: `ColorColumn::make("color")`.
pub struct ColorColumn;

impl ColorColumn {
    pub fn make(name: impl Into<String>) -> Column {
        Column::new(name, ColumnFormat::Color)
    }
}

/// A select that saves the chosen option to the row:
/// `SelectColumn::make("status").options([("draft", "Draft"), ("published", "Published")])`.
pub struct SelectColumn;

impl SelectColumn {
    pub fn make(name: impl Into<String>) -> Column {
        Column::new(name, ColumnFormat::Select { options: Vec::new() })
    }
}

/// An input that saves what's typed to the row when it loses focus or Enter is pressed:
/// `TextInputColumn::make("stock").input_type("number").rules([Rule::min_value(0)])`.
pub struct TextInputColumn;

impl TextInputColumn {
    pub fn make(name: impl Into<String>) -> Column {
        Column::new(
            name,
            ColumnFormat::TextInput {
                input_type: "text".to_owned(),
            },
        )
    }
}

pub struct IconColumn;

impl IconColumn {
    pub fn make(name: impl Into<String>) -> Column {
        Column::new(name, ColumnFormat::Boolean)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FilterKind {
    Select {
        options: Vec<SelectOption>,
        /// Several options may be picked; rows match any of them.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        multiple: bool,
    },
    /// Rules users write about the [constraints](crate::query_builder::Constraint), sent as JSON.
    QueryBuilder {
        constraints: Vec<crate::query_builder::Constraint>,
    },
    Ternary,
    /// Fields of its own, such as a date range; the browser sends each as `filters[{filter}.{field}]`.
    Form,
}

/// The values of a filter's form fields, as the [`query`](Filter::query) closure gets them.
pub struct FilterData {
    pub(crate) values: Map<String, Value>,
    pub(crate) table: String,
}

impl FilterData {
    /// A field's value; empty text counts as no value.
    pub fn get(&self, field: &str) -> Option<&Value> {
        self.values
            .get(field)
            .filter(|value| !matches!(value, Value::Null) && value.as_str() != Some(""))
    }

    /// A field's value as text, when it has one.
    pub fn str(&self, field: &str) -> Option<&str> {
        self.get(field).and_then(Value::as_str)
    }

    /// A field's value as a number, when it is one.
    pub fn number(&self, field: &str) -> Option<f64> {
        match self.get(field)? {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    /// A column of the resource's table, qualified with its name, for conditions.
    pub fn column(&self, name: &str) -> Expr {
        if self.table.is_empty() {
            return col(name);
        }
        col(format!("{}.{name}", self.table))
    }

    /// Whether any field has a value.
    pub fn is_empty(&self) -> bool {
        self.values.keys().all(|field| self.get(field).is_none())
    }
}

type FilterQueryFn = dyn Fn(&FilterData) -> Vec<Condition> + Send + Sync;
type FilterIndicateFn = dyn Fn(&FilterData) -> Vec<String> + Send + Sync;

/// What a form filter does with its fields' values.
#[derive(Clone)]
pub(crate) enum FilterQuery {
    /// A [`DateFilter`]: `from` and `until` bound the filter's column.
    DateRange,
    Custom(Arc<FilterQueryFn>),
}

impl std::fmt::Debug for FilterQuery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::DateRange => "DateRange",
            Self::Custom(_) => "Custom",
        })
    }
}

#[derive(Clone)]
pub(crate) struct FilterIndicate(Arc<FilterIndicateFn>);

impl FilterIndicate {
    pub(crate) fn call(&self, data: &FilterData) -> Vec<String> {
        (self.0)(data)
    }
}

impl std::fmt::Debug for FilterIndicate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("FilterIndicate")
    }
}

/// A table filter. Build one with [`SelectFilter::make`], [`TernaryFilter::make`],
/// [`DateFilter::make`], or [`Filter::make`] with a [`form`](Filter::form) and a
/// [`query`](Filter::query).
#[derive(Clone, Debug, Serialize)]
pub struct Filter {
    pub(crate) name: String,
    pub(crate) column: String,
    label: Option<String>,
    #[serde(flatten)]
    pub(crate) kind: FilterKind,
    #[serde(skip)]
    relationship: Option<OptionsSource>,
    #[serde(skip)]
    pub(crate) form: Vec<Field>,
    #[serde(skip)]
    pub(crate) query: Option<FilterQuery>,
    #[serde(skip)]
    pub(crate) indicate: Option<FilterIndicate>,
}

impl Filter {
    fn new(name: impl Into<String>, kind: FilterKind) -> Self {
        let name = name.into();
        Self {
            column: name.clone(),
            name,
            label: None,
            kind,
            relationship: None,
            form: Vec::new(),
            query: None,
            indicate: None,
        }
    }

    /// A filter with fields of its own: give them with [`form`](Self::form), and turn their
    /// values into conditions with [`query`](Self::query).
    ///
    /// ```ignore
    /// Filter::make("price_range")
    ///     .form([TextInput::make("min").numeric(), TextInput::make("max").numeric()])
    ///     .query(|data| {
    ///         let mut conditions = Vec::new();
    ///         if let Some(min) = data.number("min") {
    ///             conditions.push(data.column("price").ge(min));
    ///         }
    ///         if let Some(max) = data.number("max") {
    ///             conditions.push(data.column("price").le(max));
    ///         }
    ///         conditions
    ///     })
    /// ```
    pub fn make(name: impl Into<String>) -> Self {
        Self::new(name, FilterKind::Form)
    }

    /// The fields of a form filter, shown in the filter panel under its label.
    #[must_use]
    pub fn form(mut self, fields: impl IntoIterator<Item = impl Into<Field>>) -> Self {
        self.form = fields.into_iter().map(Into::into).collect();
        self
    }

    /// The conditions a form filter adds, from its fields' values. It runs only when a field has
    /// a value; [`FilterData::column`] names the resource's own columns.
    #[must_use]
    pub fn query(mut self, query: impl Fn(&FilterData) -> Vec<Condition> + Send + Sync + 'static) -> Self {
        self.query = Some(FilterQuery::Custom(Arc::new(query)));
        self
    }

    /// The labels shown over the table while a form filter is active, one per removable chip,
    /// in place of one per filled field.
    #[must_use]
    pub fn indicate(mut self, indicate: impl Fn(&FilterData) -> Vec<String> + Send + Sync + 'static) -> Self {
        self.indicate = Some(FilterIndicate(Arc::new(indicate)));
        self
    }

    /// A form filter's values in a list request's `filters`, keyed by field name.
    pub(crate) fn data(&self, filters: &std::collections::HashMap<String, String>, table: &str) -> FilterData {
        let mut values = Map::new();
        for field in Form::make().schema(self.form.clone()).visible(false) {
            let key = format!("{}.{}", self.name, field.name());
            values.insert(
                field.name().to_owned(),
                filters
                    .get(&key)
                    .map_or(Value::Null, |value| Value::String(value.clone())),
            );
        }
        FilterData {
            values,
            table: table.to_owned(),
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Filter on another column than the filter's name.
    #[must_use]
    pub fn column(mut self, column: impl Into<String>) -> Self {
        self.column = column.into();
        self
    }

    #[must_use]
    pub fn options<V: Into<String>, L: Into<String>>(mut self, list: impl IntoIterator<Item = (V, L)>) -> Self {
        if let FilterKind::Select { options: existing, .. } = &mut self.kind {
            *existing = options(list);
        }
        self
    }

    /// Let users pick several of a select filter's options: rows match any of them. The
    /// browser sends them separated by commas.
    #[must_use]
    pub fn multiple(mut self) -> Self {
        if let FilterKind::Select { multiple, .. } = &mut self.kind {
            *multiple = true;
        }
        self
    }

    /// The columns a [`QueryBuilder`](crate::query_builder::QueryBuilder) filter writes rules
    /// about.
    #[must_use]
    pub fn constraints(mut self, constraints: impl IntoIterator<Item = crate::query_builder::Constraint>) -> Self {
        if let FilterKind::QueryBuilder { constraints: existing } = &mut self.kind {
            *existing = constraints.into_iter().collect();
        }
        self
    }

    pub(crate) fn query_builder(name: impl Into<String>) -> Self {
        Self::new(
            name,
            FilterKind::QueryBuilder {
                constraints: Vec::new(),
            },
        )
    }

    /// The values a filter's request value holds: a multiple select's, split at commas.
    pub(crate) fn values(&self, value: &str) -> Vec<String> {
        match &self.kind {
            FilterKind::Select { multiple: true, .. } => value
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect(),
            _ => vec![value.to_owned()],
        }
    }

    /// Load the options from another table, as `SelectFilter::make("category_id").relationship("categories", "name")`.
    #[must_use]
    pub fn relationship(mut self, table: impl Into<String>, title: impl Into<String>) -> Self {
        self.relationship = Some(OptionsSource::new(table, title));
        self
    }

    pub(crate) fn has_relationship(&self) -> bool {
        self.relationship.is_some()
    }

    pub(crate) fn resolved_label(&self) -> String {
        self.label.clone().unwrap_or_else(|| crate::headline(&self.name))
    }
}

pub struct SelectFilter;

impl SelectFilter {
    pub fn make(name: impl Into<String>) -> Filter {
        Filter::new(
            name,
            FilterKind::Select {
                options: Vec::new(),
                multiple: false,
            },
        )
    }
}

pub struct TernaryFilter;

impl TernaryFilter {
    pub fn make(name: impl Into<String>) -> Filter {
        Filter::new(name, FilterKind::Ternary)
    }
}

/// A date range on a date or date-time column: rows on or after `from`, and on or before
/// `until`, either of them optional.
pub struct DateFilter;

impl DateFilter {
    pub fn make(name: impl Into<String>) -> Filter {
        let mut filter = Filter::new(name, FilterKind::Form);
        filter.form = vec![DatePicker::make("from"), DatePicker::make("until")];
        filter.query = Some(FilterQuery::DateRange);
        filter
    }
}

/// Whether `text` is a date as `2026-12-31`.
pub(crate) fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

/// A way to group a table's rows: by a column's value, with a heading row over each group.
/// Pass groups to [`Table::groups`].
#[derive(Clone, Debug, Serialize)]
pub struct Group {
    pub(crate) column: String,
    label: Option<String>,
    /// Group date-times by their day.
    pub(crate) date: bool,
    collapsible: bool,
    /// Labels for the stored values, as `("draft", "Draft")`.
    #[serde(skip)]
    pub(crate) options: Vec<SelectOption>,
}

impl Group {
    /// Group by `column`, the resource's own or a related one such as `category.name`.
    pub fn make(column: impl Into<String>) -> Self {
        Self {
            column: column.into(),
            label: None,
            date: false,
            collapsible: false,
            options: Vec::new(),
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Group by the day of a date or date-time column.
    #[must_use]
    pub fn date(mut self) -> Self {
        self.date = true;
        self
    }

    /// Let users fold a group's rows away under its heading.
    #[must_use]
    pub fn collapsible(mut self) -> Self {
        self.collapsible = true;
        self
    }

    /// Show each stored value's label in the group's heading.
    #[must_use]
    pub fn options<V: Into<String>, L: Into<String>>(mut self, list: impl IntoIterator<Item = (V, L)>) -> Self {
        self.options = options(list);
        self
    }

    pub(crate) fn resolved_label(&self) -> String {
        self.label
            .clone()
            .unwrap_or_else(|| crate::headline(self.column.split('.').next().unwrap_or(&self.column)))
    }

    /// The heading of the group a row with `value` belongs to, before translation, and the key
    /// that tells groups apart.
    pub(crate) fn title(&self, value: &Value) -> (String, String) {
        let text = match value {
            Value::Null => return (String::new(), String::new()),
            Value::String(text) => text.clone(),
            Value::Bool(flag) => flag.to_string(),
            other => other.to_string(),
        };
        let key = if self.date {
            text.chars().take(10).collect()
        } else {
            text
        };
        let title = self
            .options
            .iter()
            .find(|option| option.value == key)
            .map_or_else(|| key.clone(), |option| option.label.clone());
        (key, title)
    }
}

type RecordUrlFn = dyn Fn(&Map<String, Value>) -> Option<String> + Send + Sync;

/// Where clicking a row goes.
#[derive(Clone, Default)]
pub(crate) enum RecordUrl {
    /// The view page, or the edit page when the viewer can't view the row.
    #[default]
    Default,
    None,
    Custom(Arc<RecordUrlFn>),
}

impl std::fmt::Debug for RecordUrl {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Default => "Default",
            Self::None => "None",
            Self::Custom(_) => "Custom",
        })
    }
}

/// A screen width, as Tailwind's breakpoints name them: `sm` is 640 pixels, `md` 768, `lg` 1024,
/// and `xl` 1280.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Breakpoint {
    Sm,
    Md,
    Lg,
    Xl,
}

/// How a table lays out its rows. Build one with [`Split::from`] or [`Stack::make`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TableLayout {
    /// Rows and columns, scrolling sideways when the columns don't fit.
    #[default]
    Table,
    /// Rows and columns from `from` up; on narrower screens, each row is a card with its columns
    /// stacked.
    Split { from: Breakpoint },
    /// Each row is a card with its columns stacked, on every screen.
    Stack,
}

/// A table that is rows and columns on wide screens and cards on narrow ones.
pub struct Split;

impl Split {
    /// Rows and columns from `breakpoint` up, and cards below it.
    pub fn from(breakpoint: Breakpoint) -> TableLayout {
        TableLayout::Split { from: breakpoint }
    }
}

/// A table whose rows are always cards.
pub struct Stack;

impl Stack {
    pub fn make() -> TableLayout {
        TableLayout::Stack
    }
}

/// A resource's list table: columns, filters, default sort, and page size.
#[derive(Clone, Debug)]
pub struct Table {
    pub(crate) columns: Vec<Column>,
    pub(crate) filters: Vec<Filter>,
    pub(crate) default_sort: Option<(String, bool)>,
    pub(crate) exportable: bool,
    pub(crate) queue_exports_over: Option<u64>,
    pub(crate) importer: Option<crate::imports::Importer>,
    pub(crate) reorder_column: Option<String>,
    pub(crate) per_page: u64,
    pub(crate) per_page_options: Vec<u64>,
    pub(crate) bulk_delete: bool,
    pub(crate) striped: bool,
    pub(crate) actions: Vec<Action>,
    pub(crate) bulk_actions: Vec<Action>,
    pub(crate) header_actions: Vec<Action>,
    pub(crate) groups: Vec<Group>,
    pub(crate) default_group: Option<String>,
    pub(crate) record_url: RecordUrl,
    empty_state_heading: Option<String>,
    empty_state_description: Option<String>,
    empty_state_icon: Option<String>,
    pub(crate) empty_state_actions: Vec<Action>,
    persist_state: bool,
    layout: TableLayout,
    /// How many cards a row of cards holds, from each breakpoint up.
    content_grid: Vec<(Breakpoint, u8)>,
    pub(crate) defer_loading: bool,
    poll: Option<u64>,
}

impl Table {
    pub fn make() -> Self {
        Self {
            columns: Vec::new(),
            filters: Vec::new(),
            default_sort: None,
            exportable: false,
            queue_exports_over: None,
            importer: None,
            reorder_column: None,
            per_page: 10,
            per_page_options: vec![10, 25, 50, 100],
            bulk_delete: true,
            striped: false,
            actions: Vec::new(),
            bulk_actions: Vec::new(),
            header_actions: Vec::new(),
            groups: Vec::new(),
            default_group: None,
            record_url: RecordUrl::Default,
            empty_state_heading: None,
            empty_state_description: None,
            empty_state_icon: None,
            empty_state_actions: Vec::new(),
            persist_state: false,
            layout: TableLayout::Table,
            content_grid: Vec::new(),
            defer_loading: false,
            poll: None,
        }
    }

    /// Ways users may group the rows, picked from a menu over the table.
    #[must_use]
    pub fn groups(mut self, groups: impl IntoIterator<Item = Group>) -> Self {
        self.groups = groups.into_iter().collect();
        self
    }

    /// The group the table starts with: one of [`groups`](Self::groups), by column.
    #[must_use]
    pub fn default_group(mut self, column: impl Into<String>) -> Self {
        self.default_group = Some(column.into());
        self
    }

    /// Where clicking a row goes, from the row's values; `None` leaves that row unlinked. By
    /// default rows go to their view page, or their edit page when the viewer can't view them.
    #[must_use]
    pub fn record_url(mut self, url: impl Fn(&Map<String, Value>) -> Option<String> + Send + Sync + 'static) -> Self {
        self.record_url = RecordUrl::Custom(Arc::new(url));
        self
    }

    /// Rows that clicking doesn't open.
    #[must_use]
    pub fn without_record_urls(mut self) -> Self {
        self.record_url = RecordUrl::None;
        self
    }

    /// The heading when the table has no rows, in place of "No products".
    #[must_use]
    pub fn empty_state_heading(mut self, heading: impl Into<String>) -> Self {
        self.empty_state_heading = Some(heading.into());
        self
    }

    /// Text under the empty state's heading.
    #[must_use]
    pub fn empty_state_description(mut self, description: impl Into<String>) -> Self {
        self.empty_state_description = Some(description.into());
        self
    }

    /// The empty state's icon, a Heroicons outline name.
    #[must_use]
    pub fn empty_state_icon(mut self, icon: impl Into<String>) -> Self {
        self.empty_state_icon = Some(icon.into());
        self
    }

    /// Actions under the empty state, run as header actions; in place of the create button.
    #[must_use]
    pub fn empty_state_actions(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        self.empty_state_actions = actions.into_iter().collect();
        self
    }

    /// Keep the search, sort, filters, grouping, and page size when users leave the list and come
    /// back, for as long as the browser tab is open.
    #[must_use]
    pub fn persist_state(mut self) -> Self {
        self.persist_state = true;
        self
    }

    /// How the rows are laid out: [`Split::from`] a breakpoint, so phones show cards, or
    /// [`Stack::make`], for cards on every screen.
    #[must_use]
    pub fn layout(mut self, layout: TableLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Lay cards out in a grid: how many cards side by side from each breakpoint up, such as
    /// `[(Breakpoint::Md, 2), (Breakpoint::Xl, 3)]`. A table without a card layout gets
    /// [`Stack::make`].
    #[must_use]
    pub fn content_grid(mut self, columns: impl IntoIterator<Item = (Breakpoint, u8)>) -> Self {
        self.content_grid = columns
            .into_iter()
            .map(|(breakpoint, count)| (breakpoint, count.clamp(1, 4)))
            .collect();
        if self.layout == TableLayout::Table {
            self.layout = TableLayout::Stack;
        }
        self
    }

    /// Show the page first and load the rows right after, so a slow query doesn't hold up the
    /// page. The rows come as an Inertia deferred prop.
    #[must_use]
    pub fn defer_loading(mut self) -> Self {
        self.defer_loading = true;
        self
    }

    /// Reload the rows every `seconds` seconds, keeping the selection, search, and filters.
    #[must_use]
    pub fn poll(mut self, seconds: u64) -> Self {
        self.poll = Some(seconds.max(1));
        self
    }

    /// The group called `column`, if the table has it.
    pub(crate) fn group(&self, column: &str) -> Option<&Group> {
        self.groups.iter().find(|group| group.column == column)
    }

    #[must_use]
    pub fn columns(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        self.columns = columns.into_iter().collect();
        self
    }

    #[must_use]
    pub fn filters(mut self, filters: impl IntoIterator<Item = Filter>) -> Self {
        self.filters = filters.into_iter().collect();
        self
    }

    #[must_use]
    pub fn default_sort(mut self, column: impl Into<String>, descending: bool) -> Self {
        self.default_sort = Some((column.into(), descending));
        self
    }

    #[must_use]
    pub fn per_page(mut self, per_page: u64) -> Self {
        self.per_page = per_page.clamp(1, 500);
        self
    }

    #[must_use]
    pub fn per_page_options(mut self, options: impl IntoIterator<Item = u64>) -> Self {
        self.per_page_options = options.into_iter().collect();
        self
    }

    #[must_use]
    pub fn without_bulk_delete(mut self) -> Self {
        self.bulk_delete = false;
        self
    }

    /// Add an Import button that creates and updates records from a CSV file, in a queued job. See
    /// [`imports`](crate::imports).
    #[must_use]
    pub fn importer(mut self, importer: crate::imports::Importer) -> Self {
        self.importer = Some(importer);
        self
    }

    /// Offer a CSV download of the table's columns, for the filtered rows or the selected ones.
    #[must_use]
    pub fn exportable(mut self) -> Self {
        self.exportable = true;
        self
    }

    /// Export more than `rows` rows in a queued job, which notifies the user with a download link
    /// when the file is ready. Smaller exports still download right away; `0` queues every export.
    /// Implies [`exportable`](Self::exportable). See [`exports`](crate::exports).
    #[must_use]
    pub fn queue_exports_over(mut self, rows: u64) -> Self {
        self.exportable = true;
        self.queue_exports_over = Some(rows);
        self
    }

    /// Let users drag rows into order, stored as integers in `column` (such as `sort_order`).
    /// Reordering sorts the table by that column; new records go to the end.
    #[must_use]
    pub fn reorderable(mut self, column: impl Into<String>) -> Self {
        self.reorder_column = Some(column.into());
        self
    }

    #[must_use]
    pub fn striped(mut self) -> Self {
        self.striped = true;
        self
    }

    /// Actions on each row, also shown on the view page.
    #[must_use]
    pub fn actions(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        // Groups added before stay, after these.
        let groups = std::mem::take(&mut self.actions)
            .into_iter()
            .filter(|action| action.group.is_some());
        self.actions = actions.into_iter().chain(groups).collect();
        self
    }

    /// Record actions behind one menu button in each row. Add as many groups as you like; each
    /// gets its own button, after the row's other actions.
    #[must_use]
    pub fn action_group(mut self, group: ActionGroup) -> Self {
        let id = next_group(&self.actions);
        self.actions.extend(group.into_actions(id));
        self
    }

    /// Bulk actions behind one menu button on the bulk bar.
    #[must_use]
    pub fn bulk_action_group(mut self, group: ActionGroup) -> Self {
        let id = next_group(&self.bulk_actions);
        self.bulk_actions.extend(group.into_actions(id));
        self
    }

    /// Header actions behind one menu button in the list page's header.
    #[must_use]
    pub fn header_action_group(mut self, group: ActionGroup) -> Self {
        let id = next_group(&self.header_actions);
        self.header_actions.extend(group.into_actions(id));
        self
    }

    /// Actions on the selected rows, next to "Delete selected".
    #[must_use]
    pub fn bulk_actions(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        // Groups added before stay, after these.
        let groups = std::mem::take(&mut self.bulk_actions)
            .into_iter()
            .filter(|action| action.group.is_some());
        self.bulk_actions = actions.into_iter().chain(groups).collect();
        self
    }

    /// Actions in the list page's header, next to "New".
    #[must_use]
    pub fn header_actions(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        // Groups added before stay, after these.
        let groups = std::mem::take(&mut self.header_actions)
            .into_iter()
            .filter(|action| action.group.is_some());
        self.header_actions = actions.into_iter().chain(groups).collect();
        self
    }

    /// The action called `name` in `scope`.
    pub(crate) fn action(&self, scope: ActionScope, name: &str) -> Option<&Action> {
        let list = match scope {
            ActionScope::Record => &self.actions,
            ActionScope::Bulk => &self.bulk_actions,
            ActionScope::Header => {
                return self
                    .header_actions
                    .iter()
                    .chain(&self.empty_state_actions)
                    .find(|action| action.name == name);
            }
        };
        list.iter().find(|action| action.name == name)
    }

    pub(crate) async fn to_json(&self) -> laravel::Result<Value> {
        let mut columns = Vec::new();
        for column in &self.columns {
            let mut value = serde_json::to_value(column)?;
            value["label"] = json!(column.resolved_label());
            if column.relationship.is_some()
                && let Some(options) = column.select_options().await?
            {
                value["format"]["options"] = serde_json::to_value(options)?;
            }
            columns.push(value);
        }
        let mut filters = Vec::new();
        for filter in &self.filters {
            let mut value = serde_json::to_value(filter)?;
            value["label"] = json!(filter.resolved_label());
            if let Some(source) = &filter.relationship {
                value["options"] = serde_json::to_value(source.load().await?)?;
            }
            if matches!(filter.kind, FilterKind::Form) {
                value["form"] = Form::make().schema(filter.form.clone()).to_json_preloaded().await?;
            }
            if let FilterKind::QueryBuilder { constraints } = &filter.kind {
                let mut list = Vec::new();
                for constraint in constraints {
                    let mut item = serde_json::to_value(constraint)?;
                    item["label"] = json!(constraint.resolved_label());
                    if let Some(source) = &constraint.relationship {
                        item["options"] = serde_json::to_value(source.load().await?)?;
                    }
                    list.push(item);
                }
                value["constraints"] = Value::Array(list);
            }
            filters.push(value);
        }
        Ok(json!({
            "columns": columns,
            "filters": filters,
            "searchable": self.columns.iter().any(|column| column.searchable),
            "searchableIndividually": self.columns.iter().any(|column| column.searchable_individually),
            "perPageOptions": self.per_page_options,
            "bulkDelete": self.bulk_delete,
            "striped": self.striped,
            "exportable": self.exportable,
            "queueExportsOver": self.queue_exports_over,
            "importer": self.importer.as_ref().map(crate::imports::Importer::to_json),
            "reorderColumn": self.reorder_column,
            "actions": actions::to_json(&self.actions).await?,
            "bulkActions": actions::to_json(&self.bulk_actions).await?,
            "headerActions": actions::to_json(&self.header_actions).await?,
            "groups": self
                .groups
                .iter()
                .map(|group| {
                    let mut value = serde_json::to_value(group).unwrap_or_default();
                    value["label"] = json!(group.resolved_label());
                    value
                })
                .collect::<Vec<_>>(),
            "defaultGroup": self.default_group,
            "recordUrls": match self.record_url {
                RecordUrl::Default => "default",
                RecordUrl::None => "none",
                RecordUrl::Custom(_) => "custom",
            },
            "emptyState": {
                "heading": self.empty_state_heading,
                "description": self.empty_state_description,
                "icon": self.empty_state_icon,
                "actions": actions::to_json(&self.empty_state_actions).await?,
            },
            "persistState": self.persist_state,
            "layout": self.layout,
            "contentGrid": self
                .content_grid
                .iter()
                .map(|(breakpoint, count)| (json!(breakpoint).as_str().unwrap_or_default().to_owned(), json!(count)))
                .collect::<Map<String, Value>>(),
            "deferLoading": self.defer_loading,
            "poll": self.poll,
        }))
    }
}

/// The id for a new group of `actions`, after the groups already in it.
fn next_group(actions: &[Action]) -> usize {
    actions
        .iter()
        .filter_map(|action| action.group.as_ref().map(|group| group.id + 1))
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_state_actions_run_as_header_actions() {
        let table = Table::make()
            .header_actions([Action::make("archive")])
            .empty_state_actions([Action::make("import")]);
        assert!(table.action(ActionScope::Header, "archive").is_some());
        assert!(table.action(ActionScope::Header, "import").is_some());
        assert!(table.action(ActionScope::Record, "import").is_none());
    }

    #[test]
    fn action_groups_get_their_own_ids_and_survive_later_actions() {
        let table = Table::make()
            .action_group(ActionGroup::make([Action::make("a"), Action::make("b")]))
            .action_group(ActionGroup::make([Action::make("c")]).label("More"))
            .actions([Action::make("d")]);
        let names: Vec<&str> = table.actions.iter().map(Action::name).collect();
        assert_eq!(names, ["d", "a", "b", "c"]);
        let ids: Vec<Option<usize>> = table
            .actions
            .iter()
            .map(|action| action.group.as_ref().map(|group| group.id))
            .collect();
        assert_eq!(ids, [None, Some(0), Some(0), Some(1)]);
        // Grouped actions still run by name.
        assert!(table.action(ActionScope::Record, "c").is_some());
    }

    #[test]
    #[should_panic(expected = "modal width")]
    fn unknown_modal_widths_panic() {
        let _ = Action::make("a").modal_width("huge");
    }

    #[test]
    fn groups_title_rows_by_value_label_or_day() {
        let status = Group::make("status").options([("draft", "Draft")]);
        assert_eq!(status.title(&json!("draft")), ("draft".to_owned(), "Draft".to_owned()));
        assert_eq!(status.title(&json!("other")), ("other".to_owned(), "other".to_owned()));
        assert_eq!(status.title(&Value::Null), (String::new(), String::new()));
        let day = Group::make("created_at").date();
        assert_eq!(day.title(&json!("2026-12-05 10:30:00")).0, "2026-12-05");
        assert_eq!(Group::make("category.name").resolved_label(), "Category");
    }

    #[test]
    fn dates_are_checked_before_they_reach_a_query() {
        assert!(is_date("2026-12-31"));
        assert!(!is_date("2026-12-1"));
        assert!(!is_date("31-12-2026"));
        assert!(!is_date("2026-12-31' or 1=1"));
    }
}
