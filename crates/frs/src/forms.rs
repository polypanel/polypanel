//! Form fields, declared in Rust and rendered by the `@frs/react` form components.

use laravel::validation::{DatabaseRules as _, Rule, Rules};
use serde::Serialize;
use serde_json::{Value, json};

use crate::relationships::OptionsSource;

/// The kind of input a [`Field`] renders as, which also decides how its submitted value is cast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    Email,
    Password,
    Number,
    Textarea,
    Select,
    Toggle,
    Date,
    DateTime,
    Section,
    Grid,
    Fieldset,
    Tabs,
    Tab,
}

impl FieldKind {
    /// Whether this component lays out other components instead of holding a value.
    pub fn is_layout(self) -> bool {
        matches!(
            self,
            Self::Section | Self::Grid | Self::Fieldset | Self::Tabs | Self::Tab
        )
    }
}

/// One option of a select field or filter.
#[derive(Clone, Debug, Serialize)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

pub(crate) fn options<V: Into<String>, L: Into<String>>(
    options: impl IntoIterator<Item = (V, L)>,
) -> Vec<SelectOption> {
    options
        .into_iter()
        .map(|(value, label)| SelectOption {
            value: value.into(),
            label: label.into(),
        })
        .collect()
}

/// A form field. Build one with [`TextInput`], [`Textarea`], [`Select`], [`Toggle`], or
/// [`DatePicker`], then chain modifiers such as [`required`](Self::required).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub(crate) name: String,
    pub(crate) kind: FieldKind,
    label: Option<String>,
    pub(crate) required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    placeholder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    helper_text: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) options: Vec<SelectOption>,
    #[serde(skip)]
    pub(crate) relationship: Option<OptionsSource>,
    numeric_options: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) default: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_length: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_length: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    step: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rows: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prefix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suffix: Option<String>,
    column_span: u8,
    disabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    columns: Option<u8>,
    collapsible: bool,
    collapsed: bool,
    #[serde(skip)]
    pub(crate) children: Vec<Field>,
    #[serde(skip)]
    pub(crate) dehydrated: bool,
    #[serde(skip)]
    unique: bool,
    #[serde(skip)]
    pub(crate) hidden_on_edit: bool,
}

impl Field {
    fn new(name: impl Into<String>, kind: FieldKind) -> Self {
        Self {
            name: name.into(),
            kind,
            label: None,
            required: false,
            placeholder: None,
            helper_text: None,
            options: Vec::new(),
            relationship: None,
            numeric_options: false,
            default: None,
            min_length: None,
            max_length: None,
            min: None,
            max: None,
            step: None,
            rows: None,
            prefix: None,
            suffix: None,
            column_span: 1,
            disabled: false,
            description: None,
            columns: None,
            collapsible: false,
            collapsed: false,
            children: Vec::new(),
            dehydrated: true,
            unique: false,
            hidden_on_edit: false,
        }
    }

    /// The column this field reads and writes.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> FieldKind {
        self.kind
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn helper_text(mut self, text: impl Into<String>) -> Self {
        self.helper_text = Some(text.into());
        self
    }

    #[must_use]
    pub fn default(mut self, value: impl Into<Value>) -> Self {
        self.default = Some(value.into());
        self
    }

    #[must_use]
    pub fn min_length(mut self, length: usize) -> Self {
        self.min_length = Some(length);
        self
    }

    #[must_use]
    pub fn max_length(mut self, length: usize) -> Self {
        self.max_length = Some(length);
        self
    }

    #[must_use]
    pub fn min_value(mut self, min: f64) -> Self {
        self.min = Some(min);
        self
    }

    #[must_use]
    pub fn max_value(mut self, max: f64) -> Self {
        self.max = Some(max);
        self
    }

    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    #[must_use]
    pub fn rows(mut self, rows: u32) -> Self {
        self.rows = Some(rows);
        self
    }

    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    #[must_use]
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }

    /// How many of the form's grid columns the field spans, or `full` with [`column_span_full`](Self::column_span_full).
    #[must_use]
    pub fn column_span(mut self, span: u8) -> Self {
        self.column_span = span.max(1);
        self
    }

    #[must_use]
    pub fn column_span_full(mut self) -> Self {
        self.column_span = u8::MAX;
        self
    }

    /// Show the field without letting users change it. Disabled fields are never saved.
    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self.dehydrated = false;
        self
    }

    /// Reject values another row of the resource's table already has.
    #[must_use]
    pub fn unique(mut self) -> Self {
        self.unique = true;
        self
    }

    /// Leave the field out of the edit form, as for a password that is only set on create.
    #[must_use]
    pub fn hidden_on_edit(mut self) -> Self {
        self.hidden_on_edit = true;
        self
    }

    #[must_use]
    pub fn options<V: Into<String>, L: Into<String>>(mut self, list: impl IntoIterator<Item = (V, L)>) -> Self {
        self.options = options(list);
        self
    }

    /// Load the options from another table, as `Select::make("category_id").relationship("categories", "name")`.
    /// Values are integer keys; call [`string_keys`](Self::string_keys) for UUIDs or other text keys.
    #[must_use]
    pub fn relationship(mut self, table: impl Into<String>, title: impl Into<String>) -> Self {
        self.relationship = Some(OptionsSource::new(table, title));
        self.numeric_options = true;
        self
    }

    /// The related table's key column, when it isn't `id`.
    #[must_use]
    pub fn relationship_key(mut self, column: impl Into<String>) -> Self {
        if let Some(source) = &mut self.relationship {
            source.key = column.into();
        }
        self
    }

    #[must_use]
    pub fn string_keys(mut self) -> Self {
        if let Some(source) = &mut self.relationship {
            source.numeric_keys = false;
        }
        self.numeric_options = false;
        self
    }

    /// The components inside a layout component, such as a section's fields or a tab's content.
    #[must_use]
    pub fn schema(mut self, components: impl IntoIterator<Item = Field>) -> Self {
        self.children = components.into_iter().collect();
        self
    }

    /// The tabs of [`Tabs`], each made with [`Tab::make`].
    #[must_use]
    pub fn tabs(self, tabs: impl IntoIterator<Item = Field>) -> Self {
        self.schema(tabs)
    }

    /// How many grid columns a layout component lays its children out in.
    #[must_use]
    pub fn columns(mut self, columns: u8) -> Self {
        self.columns = Some(columns.clamp(1, 4));
        self
    }

    /// Text under a section's heading.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Let users collapse a section.
    #[must_use]
    pub fn collapsible(mut self) -> Self {
        self.collapsible = true;
        self
    }

    /// Start a section collapsed.
    #[must_use]
    pub fn collapsed(mut self) -> Self {
        self.collapsible = true;
        self.collapsed = true;
        self
    }

    fn collect_leaves<'a>(&'a self, editing: bool, leaves: &mut Vec<&'a Field>) {
        if editing && self.hidden_on_edit {
            return;
        }
        if self.kind.is_layout() {
            for child in &self.children {
                child.collect_leaves(editing, leaves);
            }
        } else {
            leaves.push(self);
        }
    }

    fn to_json(&self, editing: bool, options: &std::collections::HashMap<String, Vec<SelectOption>>) -> Option<Value> {
        if editing && self.hidden_on_edit {
            return None;
        }
        let mut value = serde_json::to_value(self).ok()?;
        value["label"] = json!(if self.kind.is_layout() {
            self.label.clone().unwrap_or_default()
        } else {
            self.resolved_label()
        });
        if let Some(loaded) = options.get(&self.name) {
            value["options"] = json!(loaded);
        }
        if self.kind.is_layout() {
            let children: Vec<Value> = self
                .children
                .iter()
                .filter_map(|child| child.to_json(editing, options))
                .collect();
            value["schema"] = Value::Array(children);
        }
        Some(value)
    }

    pub(crate) fn has_numeric_options(&self) -> bool {
        self.numeric_options
    }

    pub(crate) fn resolved_label(&self) -> String {
        self.label.clone().unwrap_or_else(|| crate::headline(&self.name))
    }

    pub(crate) fn rules(&self, table: &str, ignore_id: Option<&Value>) -> Vec<Rule> {
        let mut rules = Vec::new();
        if self.required {
            rules.push(Rule::required());
        }
        match self.kind {
            FieldKind::Email => rules.push(Rule::email()),
            FieldKind::Date => rules.push(Rule::date()),
            FieldKind::DateTime => rules.push(Rule::datetime()),
            FieldKind::Select if self.relationship.is_some() => {
                let source = self.relationship.as_ref().expect("checked above");
                rules.push(if source.numeric_keys {
                    Rule::exists_in::<i64>(source.table.clone(), source.key.clone()).into()
                } else {
                    Rule::exists_in::<String>(source.table.clone(), source.key.clone()).into()
                });
            }
            FieldKind::Select if !self.options.is_empty() => {
                rules.push(Rule::one_of(self.options.iter().map(|option| option.value.clone())));
            }
            _ => {}
        }
        if let Some(min) = self.min_length {
            rules.push(Rule::min_length(min));
        }
        if let Some(max) = self.max_length {
            rules.push(Rule::max_length(max));
        }
        if let Some(min) = self.min {
            rules.push(Rule::min_value(min));
        }
        if let Some(max) = self.max {
            rules.push(Rule::max_value(max));
        }
        if self.unique {
            let unique = Rule::unique_in::<String>(table.to_owned(), self.name.clone());
            rules.push(match ignore_id.and_then(crate::record::key_value) {
                Some(id) => unique.ignore(id).into(),
                None => unique.into(),
            });
        }
        rules
    }
}

/// A single-line text input. Chain [`email`](TextInputExt::email), [`password`](TextInputExt::password),
/// or [`numeric`](TextInputExt::numeric) to change its type.
pub struct TextInput;

impl TextInput {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Text)
    }
}

/// Modifiers that only make sense on a [`TextInput`].
pub trait TextInputExt {
    #[must_use]
    fn email(self) -> Self;
    #[must_use]
    fn password(self) -> Self;
    #[must_use]
    fn numeric(self) -> Self;
}

impl TextInputExt for Field {
    fn email(mut self) -> Self {
        self.kind = FieldKind::Email;
        self
    }

    fn password(mut self) -> Self {
        self.kind = FieldKind::Password;
        self
    }

    fn numeric(mut self) -> Self {
        self.kind = FieldKind::Number;
        self
    }
}

pub struct Textarea;

impl Textarea {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Textarea).rows(4)
    }
}

pub struct Select;

impl Select {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Select)
    }
}

pub struct Toggle;

impl Toggle {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Toggle).default(false)
    }
}

pub struct DatePicker;

impl DatePicker {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Date)
    }
}

pub struct DateTimePicker;

impl DateTimePicker {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::DateTime)
    }
}

fn layout(kind: FieldKind, label: Option<String>) -> Field {
    let name = label
        .as_deref()
        .map_or_else(|| format!("{kind:?}").to_lowercase(), crate::slug);
    let mut field = Field::new(name, kind);
    field.label = label;
    field.dehydrated = false;
    field
}

/// A card with a heading, an optional description, and its own grid.
pub struct Section;

impl Section {
    pub fn make(heading: impl Into<String>) -> Field {
        layout(FieldKind::Section, Some(heading.into())).column_span_full()
    }
}

/// A grid of components without a card around them.
pub struct Grid;

impl Grid {
    pub fn make(columns: u8) -> Field {
        layout(FieldKind::Grid, None).columns(columns).column_span_full()
    }
}

/// A bordered group of components with a legend.
pub struct Fieldset;

impl Fieldset {
    pub fn make(label: impl Into<String>) -> Field {
        layout(FieldKind::Fieldset, Some(label.into())).column_span_full()
    }
}

/// Tabs, each made with [`Tab::make`] and passed to [`Field::tabs`].
pub struct Tabs;

impl Tabs {
    pub fn make(label: impl Into<String>) -> Field {
        layout(FieldKind::Tabs, Some(label.into())).column_span_full()
    }
}

pub struct Tab;

impl Tab {
    pub fn make(label: impl Into<String>) -> Field {
        layout(FieldKind::Tab, Some(label.into()))
    }
}

/// A resource's form: its fields and how many grid columns they're laid out in.
#[derive(Clone, Debug)]
pub struct Form {
    pub(crate) fields: Vec<Field>,
    columns: u8,
}

impl Form {
    pub fn make() -> Self {
        Self {
            fields: Vec::new(),
            columns: 2,
        }
    }

    #[must_use]
    pub fn schema(mut self, fields: impl IntoIterator<Item = Field>) -> Self {
        self.fields = fields.into_iter().collect();
        self
    }

    #[must_use]
    pub fn columns(mut self, columns: u8) -> Self {
        self.columns = columns.clamp(1, 4);
        self
    }

    /// The top-level components, layouts included.
    pub fn components(&self) -> &[Field] {
        &self.fields
    }

    /// Every field that holds a value, from inside layouts too.
    pub fn fields(&self) -> Vec<&Field> {
        self.visible(false).collect()
    }

    pub(crate) fn visible(&self, editing: bool) -> std::vec::IntoIter<&Field> {
        let mut leaves = Vec::new();
        for field in &self.fields {
            field.collect_leaves(editing, &mut leaves);
        }
        leaves.into_iter()
    }

    pub(crate) async fn to_json(&self, editing: bool) -> laravel::Result<Value> {
        let mut options = std::collections::HashMap::new();
        for field in self.visible(editing) {
            if let Some(source) = &field.relationship {
                options.insert(field.name.clone(), source.load().await?);
            }
        }
        let fields: Vec<Value> = self
            .fields
            .iter()
            .filter_map(|field| field.to_json(editing, &options))
            .collect();
        Ok(json!({ "columns": self.columns, "fields": fields }))
    }

    pub(crate) fn rules(&self, table: &str, editing: Option<&Value>) -> Rules {
        let mut rules = Rules::new();
        for field in self.visible(editing.is_some()).filter(|field| field.dehydrated) {
            rules = rules
                .field(field.name.clone(), field.rules(table, editing))
                .label(field.name.clone(), field.resolved_label().to_lowercase());
            if !field.required {
                rules = rules.nullable(field.name.clone());
            }
        }
        rules
    }
}
