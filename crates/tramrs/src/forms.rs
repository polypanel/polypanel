//! Form fields, declared in Rust and rendered by the `@tramrs/react` form components.

use laravel::validation::{DatabaseRules as _, InvalidInput, Rule, Rules, ValidationError};
use serde::Serialize;
use serde_json::{Value, json};

use crate::infolists::{EntryFormat, EntrySpec};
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
    Time,
    Checkbox,
    Radio,
    CheckboxList,
    TagsInput,
    KeyValue,
    ColorPicker,
    MarkdownEditor,
    Repeater,
    Hidden,
    Placeholder,
    /// A read-only infolist entry on a view page.
    Entry,
    Section,
    Grid,
    Fieldset,
    Tabs,
    Tab,
}

impl FieldKind {
    /// Whether the value is a list or object, stored as JSON.
    pub fn is_json(self) -> bool {
        matches!(
            self,
            Self::CheckboxList | Self::TagsInput | Self::KeyValue | Self::Repeater
        )
    }

    /// Whether the value is `true` or `false`.
    pub fn is_boolean(self) -> bool {
        matches!(self, Self::Toggle | Self::Checkbox)
    }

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
    inline: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_items: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_items: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    add_action_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) entry: Option<EntrySpec>,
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
            inline: false,
            content: None,
            min_items: None,
            max_items: None,
            add_action_label: None,
            entry: None,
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
    pub fn schema(mut self, components: impl IntoIterator<Item = impl Into<Field>>) -> Self {
        self.children = components.into_iter().map(Into::into).collect();
        self
    }

    /// The tabs of [`Tabs`], each made with [`Tab::make`].
    #[must_use]
    pub fn tabs(self, tabs: impl IntoIterator<Item = impl Into<Field>>) -> Self {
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

    pub(crate) fn collect_leaves<'a>(&'a self, editing: bool, leaves: &mut Vec<&'a Field>) {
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

    pub(crate) fn to_json(
        &self,
        editing: bool,
        options: &std::collections::HashMap<String, Vec<SelectOption>>,
    ) -> Option<Value> {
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
        if self.kind.is_layout() || self.kind == FieldKind::Repeater || !self.children.is_empty() {
            let children: Vec<Value> = self
                .children
                .iter()
                .filter_map(|child| child.to_json(editing, options))
                .collect();
            value["schema"] = Value::Array(children);
        }
        Some(value)
    }

    /// Lay out radio buttons or checkboxes in a row.
    #[must_use]
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self
    }

    /// The text a [`Placeholder`] shows.
    #[must_use]
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// The fewest items a repeater, tags input, or checkbox list accepts.
    #[must_use]
    pub fn min_items(mut self, count: usize) -> Self {
        self.min_items = Some(count);
        self
    }

    /// The most items a repeater, tags input, or checkbox list accepts.
    #[must_use]
    pub fn max_items(mut self, count: usize) -> Self {
        self.max_items = Some(count);
        self
    }

    /// The label of a repeater's add button.
    #[must_use]
    pub fn add_action_label(mut self, label: impl Into<String>) -> Self {
        self.add_action_label = Some(label.into());
        self
    }

    /// An infolist entry, made by converting an [`Entry`](crate::infolists::Entry).
    pub(crate) fn entry(name: impl Into<String>, spec: EntrySpec) -> Self {
        let mut field = Self::new(name, FieldKind::Entry);
        field.entry = Some(spec);
        field.dehydrated = false;
        field
    }

    /// This field as a view page entry: layouts keep their children, and each input becomes an
    /// entry formatted for its kind. Passwords, hidden fields, and placeholders have none.
    pub(crate) fn to_entry(&self) -> Option<Field> {
        let format = match self.kind {
            FieldKind::Password | FieldKind::Hidden | FieldKind::Placeholder => return None,
            FieldKind::Entry => return Some(self.clone()),
            kind if kind.is_layout() => {
                let mut layout = self.clone();
                layout.children = self.children.iter().filter_map(Field::to_entry).collect();
                return Some(layout);
            }
            FieldKind::Toggle | FieldKind::Checkbox => EntryFormat::Boolean,
            FieldKind::Date => EntryFormat::Date,
            FieldKind::DateTime => EntryFormat::DateTime,
            FieldKind::ColorPicker => EntryFormat::Color,
            FieldKind::MarkdownEditor => EntryFormat::Markdown,
            FieldKind::CheckboxList | FieldKind::TagsInput => EntryFormat::List,
            FieldKind::KeyValue => EntryFormat::KeyValue,
            FieldKind::Repeater => EntryFormat::Repeatable,
            _ => EntryFormat::Text,
        };
        let mut entry = self.clone();
        entry.kind = FieldKind::Entry;
        entry.entry = Some(EntrySpec::new(format));
        entry.required = false;
        entry.dehydrated = false;
        entry.default = None;
        entry.children = self.children.iter().filter_map(Field::to_entry).collect();
        Some(entry)
    }

    /// The empty value of a field without a default.
    pub(crate) fn empty_value(&self) -> Value {
        if let Some(default) = &self.default {
            return default.clone();
        }
        match self.kind {
            FieldKind::CheckboxList | FieldKind::TagsInput | FieldKind::Repeater => json!([]),
            FieldKind::KeyValue => json!({}),
            FieldKind::Toggle | FieldKind::Checkbox => json!(false),
            _ => Value::Null,
        }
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
            FieldKind::Select | FieldKind::Radio if !self.options.is_empty() => {
                rules.push(Rule::one_of(self.options.iter().map(|option| option.value.clone())));
            }
            FieldKind::ColorPicker => rules.push(Rule::hex_color()),
            FieldKind::CheckboxList | FieldKind::TagsInput | FieldKind::Repeater => rules.push(Rule::list()),
            _ => {}
        }
        if let Some(min) = self.min_items {
            rules.push(Rule::min_items(min));
        }
        if let Some(max) = self.max_items {
            rules.push(Rule::max_items(max));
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

pub struct TimePicker;

impl TimePicker {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Time)
    }
}

/// A single checkbox, stored as a boolean.
pub struct Checkbox;

impl Checkbox {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Checkbox)
    }
}

/// Radio buttons for one of [`options`](Field::options).
pub struct Radio;

impl Radio {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Radio)
    }
}

/// Checkboxes for any of [`options`](Field::options), stored as a JSON list.
pub struct CheckboxList;

impl CheckboxList {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::CheckboxList)
    }
}

/// Free-form tags, stored as a JSON list of strings.
pub struct TagsInput;

impl TagsInput {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::TagsInput)
    }
}

/// Key and value pairs, stored as a JSON object.
pub struct KeyValue;

impl KeyValue {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::KeyValue)
    }
}

/// A color, stored as a hex string such as `#f59e0b`.
pub struct ColorPicker;

impl ColorPicker {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::ColorPicker)
    }
}

/// Markdown text with a preview.
pub struct MarkdownEditor;

impl MarkdownEditor {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::MarkdownEditor).rows(8)
    }
}

/// A list of items, each filled in with the same [`schema`](Field::schema), stored as a JSON list
/// of objects.
pub struct Repeater;

impl Repeater {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Repeater).column_span_full()
    }
}

/// A value saved with the form but not shown, such as a default the user can't change.
pub struct Hidden;

impl Hidden {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Hidden)
    }
}

/// Read-only text in the form, which is never saved.
pub struct Placeholder;

impl Placeholder {
    pub fn make(name: impl Into<String>) -> Field {
        let mut field = Field::new(name, FieldKind::Placeholder);
        field.dehydrated = false;
        field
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
    pub fn schema(mut self, fields: impl IntoIterator<Item = impl Into<Field>>) -> Self {
        self.fields = fields.into_iter().map(Into::into).collect();
        self
    }

    pub(crate) fn column_count(&self) -> u8 {
        self.columns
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
            match field.kind {
                FieldKind::CheckboxList if !field.options.is_empty() => {
                    let values = field.options.iter().map(|option| option.value.clone());
                    rules = rules.each_value(field.name.clone(), [Rule::one_of(values)]);
                }
                FieldKind::TagsInput => {
                    rules = rules.each_value(field.name.clone(), [Rule::string(), Rule::max_length(255)]);
                }
                _ => {}
            }
        }
        rules
    }

    /// Validate `input` against every field, including each item of a repeater, whose errors are
    /// keyed like `items.0.name`.
    pub(crate) async fn validate(
        &self,
        input: &serde_json::Map<String, Value>,
        table: &str,
        editing: Option<&Value>,
    ) -> laravel::Result<()> {
        let mut invalid = InvalidInput::new();
        collect(self.rules(table, editing).validate(input).await, "", &mut invalid)?;

        for repeater in self
            .visible(editing.is_some())
            .filter(|field| field.kind == FieldKind::Repeater)
        {
            let Some(Value::Array(items)) = input.get(&repeater.name) else {
                continue;
            };
            let item_form = Form::make().schema(repeater.children.clone());
            let rules = item_form.rules(table, None);
            for (index, item) in items.iter().enumerate() {
                let Value::Object(item) = item else { continue };
                collect(
                    rules.validate(item).await,
                    &format!("{}.{index}.", repeater.name),
                    &mut invalid,
                )?;
            }
        }

        if invalid.is_empty() {
            Ok(())
        } else {
            Err(invalid.into())
        }
    }
}

fn collect(result: Result<(), ValidationError>, prefix: &str, into: &mut InvalidInput) -> laravel::Result<()> {
    match result {
        Ok(()) => Ok(()),
        Err(ValidationError::Invalid(errors)) => {
            for (field, messages) in errors.errors() {
                for message in messages {
                    into.add(format!("{prefix}{field}"), message.clone());
                }
            }
            Ok(())
        }
        Err(ValidationError::Failed(error)) => Err(error),
    }
}
