//! Table columns and filters for a resource's list page.

use laravel::validation::Rule;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::actions::{self, Action, ActionScope};
use crate::forms::{SelectOption, options};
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
        }
    }

    /// Whether the column saves values typed or picked in the table: a [`ToggleColumn`],
    /// [`SelectColumn`], or [`TextInputColumn`].
    pub fn is_editable(&self) -> bool {
        matches!(
            self.format,
            ColumnFormat::Toggle | ColumnFormat::Select { .. } | ColumnFormat::TextInput { .. }
        )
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
        matches!(self.format, ColumnFormat::Boolean | ColumnFormat::Toggle)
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
    Select { options: Vec<SelectOption> },
    Ternary,
}

/// A table filter. Build one with [`SelectFilter::make`] or [`TernaryFilter::make`].
#[derive(Clone, Debug, Serialize)]
pub struct Filter {
    pub(crate) name: String,
    pub(crate) column: String,
    label: Option<String>,
    #[serde(flatten)]
    pub(crate) kind: FilterKind,
    #[serde(skip)]
    relationship: Option<OptionsSource>,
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
        if let FilterKind::Select { options: existing } = &mut self.kind {
            *existing = options(list);
        }
        self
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
        Filter::new(name, FilterKind::Select { options: Vec::new() })
    }
}

pub struct TernaryFilter;

impl TernaryFilter {
    pub fn make(name: impl Into<String>) -> Filter {
        Filter::new(name, FilterKind::Ternary)
    }
}

/// A resource's list table: columns, filters, default sort, and page size.
#[derive(Clone, Debug)]
pub struct Table {
    pub(crate) columns: Vec<Column>,
    pub(crate) filters: Vec<Filter>,
    pub(crate) default_sort: Option<(String, bool)>,
    pub(crate) exportable: bool,
    pub(crate) reorder_column: Option<String>,
    pub(crate) per_page: u64,
    pub(crate) per_page_options: Vec<u64>,
    pub(crate) bulk_delete: bool,
    pub(crate) striped: bool,
    pub(crate) actions: Vec<Action>,
    pub(crate) bulk_actions: Vec<Action>,
    pub(crate) header_actions: Vec<Action>,
}

impl Table {
    pub fn make() -> Self {
        Self {
            columns: Vec::new(),
            filters: Vec::new(),
            default_sort: None,
            exportable: false,
            reorder_column: None,
            per_page: 10,
            per_page_options: vec![10, 25, 50, 100],
            bulk_delete: true,
            striped: false,
            actions: Vec::new(),
            bulk_actions: Vec::new(),
            header_actions: Vec::new(),
        }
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

    /// Offer a CSV download of the table's columns, for the filtered rows or the selected ones.
    #[must_use]
    pub fn exportable(mut self) -> Self {
        self.exportable = true;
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
        self.actions = actions.into_iter().collect();
        self
    }

    /// Actions on the selected rows, next to "Delete selected".
    #[must_use]
    pub fn bulk_actions(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        self.bulk_actions = actions.into_iter().collect();
        self
    }

    /// Actions in the list page's header, next to "New".
    #[must_use]
    pub fn header_actions(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        self.header_actions = actions.into_iter().collect();
        self
    }

    /// The action called `name` in `scope`.
    pub(crate) fn action(&self, scope: ActionScope, name: &str) -> Option<&Action> {
        let list = match scope {
            ActionScope::Record => &self.actions,
            ActionScope::Bulk => &self.bulk_actions,
            ActionScope::Header => &self.header_actions,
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
            filters.push(value);
        }
        Ok(json!({
            "columns": columns,
            "filters": filters,
            "searchable": self.columns.iter().any(|column| column.searchable),
            "perPageOptions": self.per_page_options,
            "bulkDelete": self.bulk_delete,
            "striped": self.striped,
            "exportable": self.exportable,
            "reorderColumn": self.reorder_column,
            "actions": actions::to_json(&self.actions).await?,
            "bulkActions": actions::to_json(&self.bulk_actions).await?,
            "headerActions": actions::to_json(&self.header_actions).await?,
        }))
    }
}
