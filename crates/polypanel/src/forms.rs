//! Form fields, declared in Rust and rendered by the `@polypanel/react` form components.

use laravel::validation::{DatabaseRules as _, InvalidInput, Rule, Rules, ValidationError};
use serde::Serialize;
use serde_json::{Map, Value, json};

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
    /// Formatted text, stored as HTML that PolyPanel cleans of anything but formatting.
    RichEditor,
    Repeater,
    /// A list of blocks of different kinds, each with its own fields, stored as JSON.
    Builder,
    Hidden,
    Placeholder,
    /// One or more uploaded files, stored on a disk; the value is each file's path.
    FileUpload,
    /// A field rendered by a React component registered under its
    /// [`component`](CustomField::make) name, such as one a plugin brings.
    Custom,
    /// A number picked on a range between [`min_value`](Field::min_value) and
    /// [`max_value`](Field::max_value).
    Slider,
    /// A row of buttons for one of [`options`](Field::options), or several with
    /// [`multiple`](Field::multiple).
    ToggleButtons,
    /// Code in a monospace editor with line numbers, such as JSON or HTML.
    CodeEditor,
    /// A one-time code, typed or pasted into a box per digit.
    OneTimeCode,
    /// A row of any of several tables: its value is `{ "type", "id" }`, stored in the
    /// `{name}_type` and `{name}_id` columns.
    MorphToSelect,
    /// A read-only infolist entry on a view page.
    Entry,
    /// A colored box with a heading, a description, and an icon. Never saved.
    Callout,
    /// A line of text, made with [`Text`]. Never saved.
    TextBlock,
    /// HTML, cleaned of scripts and anything else unsafe. Never saved.
    Html,
    /// An image from a URL. Never saved.
    Image,
    /// A heading, a description, and an icon for when there's nothing to show. Never saved.
    EmptyState,
    /// A relation manager's table, embedded in a view page's infolist.
    RelationTable,
    /// Components side by side in a row, wrapping on narrow screens.
    Flex,
    Section,
    Grid,
    Fieldset,
    Tabs,
    Tab,
    Wizard,
    Step,
}

impl FieldKind {
    /// Whether the value is a list or object, stored as JSON.
    pub fn is_json(self) -> bool {
        matches!(
            self,
            Self::CheckboxList | Self::TagsInput | Self::KeyValue | Self::Repeater | Self::Builder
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
            Self::Section
                | Self::Grid
                | Self::Flex
                | Self::Fieldset
                | Self::Tabs
                | Self::Tab
                | Self::Wizard
                | Self::Step
        )
    }

    /// Whether this component only shows something, in forms and infolists alike, and holds no
    /// value.
    pub fn is_decoration(self) -> bool {
        matches!(
            self,
            Self::Callout | Self::TextBlock | Self::Html | Self::Image | Self::EmptyState | Self::RelationTable
        )
    }
}

/// One option of a select field or filter.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
    /// For a select that [depends on](Field::depends_on) another field: the value that field
    /// must have for this option to show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

pub(crate) fn options<V: Into<String>, L: Into<String>>(
    options: impl IntoIterator<Item = (V, L)>,
) -> Vec<SelectOption> {
    options
        .into_iter()
        .map(|(value, label)| SelectOption {
            value: value.into(),
            label: label.into(),
            parent: None,
        })
        .collect()
}

/// When a field shows, judged from the value of another field in the same form (or the same
/// repeater item). A hidden field is neither validated nor saved.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Condition {
    field: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    values: Vec<Value>,
    filled: bool,
    negate: bool,
}

impl Condition {
    fn new(field: impl Into<String>, values: Vec<Value>, filled: bool, negate: bool) -> Self {
        Self {
            field: field.into(),
            values,
            filled,
            negate,
        }
    }

    /// Whether the condition holds for `data`.
    pub fn matches(&self, data: &serde_json::Map<String, Value>) -> bool {
        let current = data.get(&self.field).unwrap_or(&Value::Null);
        let holds = if self.filled {
            is_filled(current)
        } else {
            match current {
                // A checkbox list matches when any of its checked values does.
                Value::Array(items) => items
                    .iter()
                    .any(|item| self.values.iter().any(|value| same(item, value))),
                _ => self.values.iter().any(|value| same(current, value)),
            }
        };
        holds != self.negate
    }
}

/// Compare values the way a form submits them: `1`, `1.0` and `"1"` are the same.
fn same(left: &Value, right: &Value) -> bool {
    fn text(value: &Value) -> String {
        match value {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            Value::Number(number) => match number.as_f64() {
                Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => format!("{}", float as i64),
                _ => number.to_string(),
            },
            other => other.to_string(),
        }
    }
    text(left) == text(right)
}

fn is_filled(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::String(text) => !text.trim().is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
        _ => true,
    }
}

/// When a [live](Field::live) field sends the form's state to the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Live {
    /// On each change, a moment after the user stops typing.
    Change,
    /// When the field loses focus.
    Blur,
}

/// The form's values while a [live](Field::live) field's
/// [`after_state_updated`](Field::after_state_updated) hook runs. Fields it [`set`](Self::set)s
/// change in the browser.
///
/// In a repeater item or a builder block, `get` and `set` reach the fields of the same item, and
/// a name that starts with `../` reaches the fields around the repeater, as `get("../name")`.
#[derive(Debug)]
pub struct FormState {
    data: serde_json::Map<String, Value>,
    /// The values around the item, innermost last, when the field is in a repeater or a block.
    parents: Vec<serde_json::Map<String, Value>>,
    old: Value,
    creating: bool,
}

impl FormState {
    pub(crate) fn new(data: serde_json::Map<String, Value>, old: Value, creating: bool) -> Self {
        Self {
            data,
            parents: Vec::new(),
            old,
            creating,
        }
    }

    /// The values `field` is among, and its name there: `../name` climbs out of an item.
    fn scope(&self, field: &str) -> (Option<&serde_json::Map<String, Value>>, String) {
        let (levels, name) = Self::climb(field);
        let data = match levels {
            0 => Some(&self.data),
            levels => self.parents.len().checked_sub(levels).map(|index| &self.parents[index]),
        };
        (data, name)
    }

    fn climb(field: &str) -> (usize, String) {
        let mut name = field;
        let mut levels = 0;
        while let Some(rest) = name.strip_prefix("../") {
            name = rest;
            levels += 1;
        }
        (levels, name.to_owned())
    }

    /// A field's current value.
    pub fn get(&self, field: &str) -> Option<&Value> {
        let (data, name) = self.scope(field);
        data?.get(&name).filter(|value| !value.is_null())
    }

    /// A field's value as text, when it's text and not blank.
    pub fn text(&self, field: &str) -> Option<&str> {
        self.get(field)
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
    }

    /// A field's value as a number, from a number or numeric text.
    pub fn number(&self, field: &str) -> Option<f64> {
        match self.get(field)? {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    /// Change a field's value in the form.
    pub fn set(&mut self, field: impl Into<String>, value: impl Into<Value>) {
        let (levels, name) = Self::climb(&field.into());
        let data = match levels {
            0 => Some(&mut self.data),
            levels => self
                .parents
                .len()
                .checked_sub(levels)
                .map(|index| &mut self.parents[index]),
        };
        if let Some(data) = data {
            data.insert(name, value.into());
        }
    }

    /// The changed field's value before the change.
    pub fn old(&self) -> &Value {
        &self.old
    }

    /// Whether the form creates a record, rather than editing one.
    pub fn is_creating(&self) -> bool {
        self.creating
    }
}

/// Run the `after_state_updated` hook of the field at `path` in `data`, such as `name`, or
/// `variants.0.sku` in a repeater item, or `content.2.data.title` in a builder block, and return
/// the top-level values it changed. A field that doesn't show for the values, or isn't there,
/// changes nothing.
pub(crate) fn update_live(
    form: &Form,
    editing: bool,
    data: &serde_json::Map<String, Value>,
    path: &str,
    old: Value,
) -> serde_json::Map<String, Value> {
    let segments: Vec<&str> = path.split('.').collect();
    let mut root = data.clone();
    let mut state = FormState::new(Map::new(), old, !editing);
    if !walk_live(form.components(), editing, &mut root, &segments, &mut state) {
        return Map::new();
    }
    root.into_iter()
        .filter(|(key, value)| data.get(key) != Some(value))
        .collect()
}

/// Find the field at `segments` among `fields` in `values`, run its hook with `state`, and write
/// what the hook changed back into `values`. Returns whether a hook ran.
fn walk_live(
    fields: &[Field],
    editing: bool,
    values: &mut serde_json::Map<String, Value>,
    segments: &[&str],
    state: &mut FormState,
) -> bool {
    let Some((name, rest)) = segments.split_first() else {
        return false;
    };
    let mut leaves = Vec::new();
    for field in fields {
        field.collect_leaves(editing, Some(values), &mut leaves);
    }
    let Some(field) = leaves.into_iter().find(|field| field.name() == *name) else {
        return false;
    };
    if rest.is_empty() {
        let mut own = FormState {
            data: std::mem::take(values),
            parents: std::mem::take(&mut state.parents),
            old: std::mem::take(&mut state.old),
            creating: state.creating,
        };
        field.update_state(&mut own);
        *values = own.data;
        state.parents = own.parents;
        return field.after_state_updated.is_some();
    }
    // Into a repeater item, or a builder block's data.
    let (Some(index), children) = (rest[0].parse::<usize>().ok(), field) else {
        return false;
    };
    let item_path = match children.kind {
        FieldKind::Repeater => &rest[1..],
        FieldKind::Builder if rest.get(1) == Some(&"data") => &rest[2..],
        _ => return false,
    };
    // A repeater stored as JSON text arrives as a list; anything else has no items.
    let Some(Value::Array(items)) = values.get(*name).cloned() else {
        return false;
    };
    let mut items = items;
    let Some(item) = items.get_mut(index) else {
        return false;
    };
    let (item_fields, item_values): (Vec<Field>, &mut Value) = match children.kind {
        FieldKind::Repeater => (children.children.clone(), item),
        _ => {
            let kind = item.get("type").and_then(Value::as_str).unwrap_or_default().to_owned();
            let Some(block) = children.blocks.iter().find(|block| block.name == kind) else {
                return false;
            };
            let Some(data) = item.get_mut("data") else {
                return false;
            };
            (block.children.clone(), data)
        }
    };
    let Value::Object(item_map) = item_values else {
        return false;
    };
    // The values around the item are the hook's `../`; they come back with its changes.
    state.parents.push(std::mem::take(values));
    let mut inner = std::mem::take(item_map);
    let ran = walk_live(&item_fields, editing, &mut inner, item_path, state);
    *item_map = inner;
    *values = state.parents.pop().unwrap_or_default();
    if ran {
        values.insert((*name).to_owned(), Value::Array(items));
    }
    ran
}

type StateHookFn = dyn Fn(&mut FormState) + Send + Sync;

/// A field's `after_state_updated` hook.
#[derive(Clone)]
pub(crate) struct StateHook(std::sync::Arc<StateHookFn>);

impl std::fmt::Debug for StateHook {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("StateHook")
    }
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
    /// A select with a search box.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) searchable: bool,
    /// A select that takes several options; its value is a list, stored as JSON.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) multiple: bool,
    /// Send a searchable relationship select's options with the form, instead of searching the
    /// server as the user types.
    #[serde(skip)]
    preload: bool,
    /// The fields of the modal that creates a related row from a relationship select.
    #[serde(skip)]
    pub(crate) create_option_form: Vec<Field>,
    /// A many-to-many select's pivot table.
    #[serde(skip)]
    pub(crate) pivot: Option<crate::pivots::PivotSpec>,
    /// The related row a [`has_one`](Self::has_one) layout's fields are saved to: set on the
    /// layout and on each field inside it.
    #[serde(skip)]
    pub(crate) has_one: Option<crate::has_one::HasOneSpec>,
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
    /// For a [`Wizard`]: whether users may go to any step, not only the next one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    skippable: bool,
    /// For a wizard [`Step`]: its icon.
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    visible_when: Option<Condition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    live: Option<Live>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) depends_on: Option<String>,
    #[serde(skip)]
    pub(crate) after_state_updated: Option<StateHook>,
    /// Where a [`FileUpload`] stores files, and which it takes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) upload: Option<UploadSpec>,
    /// The registered React component of a [`CustomField`].
    #[serde(skip_serializing_if = "Option::is_none")]
    component: Option<String>,
    /// Settings for a custom component, passed to it as they are.
    #[serde(skip_serializing_if = "Map::is_empty")]
    props: Map<String, Value>,
    #[serde(skip)]
    extra_rules: Vec<Rule>,
    #[serde(skip)]
    pub(crate) children: Vec<Field>,
    /// A [`Builder`]'s kinds of block.
    #[serde(skip)]
    pub(crate) blocks: Vec<Block>,
    /// The buttons a [`RichEditor`]'s toolbar shows, when not all of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    toolbar_buttons: Option<Vec<String>>,
    #[serde(skip)]
    pub(crate) dehydrated: bool,
    #[serde(skip)]
    unique: bool,
    #[serde(skip)]
    pub(crate) hidden_on_edit: bool,
    /// Text beside the label, such as "Optional" or a link's hint.
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint_icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prefix_icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suffix_icon: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    read_only: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    autofocus: bool,
    /// An input mask: `9` a digit, `a` a letter, `*` either, anything else itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    mask: Option<String>,
    /// The input's `autocomplete` attribute, such as `email` or `off`.
    #[serde(skip_serializing_if = "Option::is_none")]
    autocomplete: Option<String>,
    /// A password field with a button that shows what was typed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    revealable: bool,
    /// A repeater whose items can be copied.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    cloneable: bool,
    /// A repeater item's title, with `:name` placeholders for the item's values.
    #[serde(skip_serializing_if = "Option::is_none")]
    item_label: Option<String>,
    /// A repeater shown as a table, a row per item and a column per field.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    table: bool,
    /// A [`CodeEditor`]'s language, such as `json` or `html`.
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    /// How many digits a [`OneTimeCodeInput`] takes.
    #[serde(skip_serializing_if = "Option::is_none")]
    length: Option<usize>,
    /// The tables a [`MorphToSelect`] picks a row of.
    #[serde(skip)]
    pub(crate) morph_types: Vec<MorphType>,
    /// The columns a [`TableSelect`]'s modal shows for each row.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) table_columns: Vec<TableSelectColumn>,
    /// The icon of each of a [`ToggleButtons`]' options, by value.
    #[serde(skip_serializing_if = "Map::is_empty")]
    option_icons: Map<String, Value>,
    /// The color of each of a [`ToggleButtons`]' options, by value.
    #[serde(skip_serializing_if = "Map::is_empty")]
    option_colors: Map<String, Value>,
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
            searchable: false,
            multiple: false,
            preload: false,
            create_option_form: Vec::new(),
            pivot: None,
            has_one: None,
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
            skippable: false,
            icon: None,
            inline: false,
            content: None,
            min_items: None,
            max_items: None,
            add_action_label: None,
            entry: None,
            visible_when: None,
            live: None,
            after_state_updated: None,
            depends_on: None,
            upload: None,
            component: None,
            props: Map::new(),
            extra_rules: Vec::new(),
            children: Vec::new(),
            blocks: Vec::new(),
            toolbar_buttons: None,
            dehydrated: true,
            hint: None,
            hint_icon: None,
            prefix_icon: None,
            suffix_icon: None,
            read_only: false,
            autofocus: false,
            mask: None,
            autocomplete: None,
            revealable: false,
            cloneable: false,
            item_label: None,
            table: false,
            language: None,
            length: None,
            morph_types: Vec::new(),
            table_columns: Vec::new(),
            option_icons: Map::new(),
            option_colors: Map::new(),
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

    /// Whether the value is a list or object, stored as JSON: the JSON kinds, and a
    /// [`FileUpload`] that takes several files.
    pub fn is_json(&self) -> bool {
        self.kind.is_json()
            || self.upload.as_ref().is_some_and(|upload| upload.multiple)
            || (matches!(self.kind, FieldKind::Select | FieldKind::ToggleButtons) && self.multiple)
    }

    /// Whether the browser searches the server for this select's options as the user types: a
    /// searchable relationship select that isn't [preloaded](Self::preload).
    pub(crate) fn loads_remotely(&self) -> bool {
        self.relationship.is_some() && self.searchable && !self.preload
    }

    /// The storage disk name of a [`FileUpload`].
    pub(crate) fn upload_disk(&self) -> Option<&str> {
        self.upload.as_ref().map(|upload| upload.disk.as_str())
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Pass a setting to the field's component, as `.prop("max", 5)`. Built-in fields ignore
    /// props; a [`CustomField`] receives them.
    #[must_use]
    pub fn prop(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.props.insert(key.into(), value.into());
        self
    }

    /// The storage disk a [`FileUpload`] keeps files on, such as `public` (the default) or `s3`.
    #[must_use]
    pub fn disk(mut self, disk: impl Into<String>) -> Self {
        if let Some(upload) = &mut self.upload {
            upload.disk = disk.into();
        }
        self
    }

    /// The directory of the disk a [`FileUpload`] stores files in, such as `products`.
    #[must_use]
    pub fn directory(mut self, directory: impl Into<String>) -> Self {
        if let Some(upload) = &mut self.upload {
            upload.directory = directory.into().trim_matches('/').to_owned();
        }
        self
    }

    /// Take several files, or several options of a select or toggle buttons: the value becomes a
    /// list, stored as JSON. Limit the count with [`min_items`](Self::min_items) and
    /// [`max_items`](Self::max_items).
    #[must_use]
    pub fn multiple(mut self) -> Self {
        if let Some(upload) = &mut self.upload {
            upload.multiple = true;
        }
        if matches!(self.kind, FieldKind::Select | FieldKind::ToggleButtons) {
            self.multiple = true;
        }
        self
    }

    /// A [`CodeEditor`]'s language, such as `json`, `html`, `css`, `javascript`, or `sql`. A
    /// `json` editor only takes valid JSON.
    #[must_use]
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into().to_lowercase());
        self
    }

    /// How many digits a [`OneTimeCodeInput`] takes: 6 by default.
    #[must_use]
    pub fn length(mut self, digits: usize) -> Self {
        self.length = Some(digits.clamp(1, 12));
        self
    }

    /// The tables a [`MorphToSelect`] picks a row of, each made with [`MorphType::make`].
    #[must_use]
    pub fn types(mut self, types: impl IntoIterator<Item = MorphType>) -> Self {
        self.morph_types = types.into_iter().collect();
        self
    }

    /// The columns a [`TableSelect`]'s modal shows for each row of the related table, as
    /// `[("sku", "SKU"), ("price", "Price")]`. The title column comes first.
    #[must_use]
    pub fn table_columns<N: Into<String>, L: Into<String>>(
        mut self,
        columns: impl IntoIterator<Item = (N, L)>,
    ) -> Self {
        self.table_columns = columns
            .into_iter()
            .map(|(name, label)| TableSelectColumn {
                name: name.into(),
                label: label.into(),
            })
            .collect();
        self
    }

    /// An icon for each of a [`ToggleButtons`]' options, by value: a Heroicons outline name.
    #[must_use]
    pub fn icons<V: Into<String>, I: Into<String>>(mut self, icons: impl IntoIterator<Item = (V, I)>) -> Self {
        self.option_icons = icons
            .into_iter()
            .map(|(value, icon)| (value.into(), Value::String(icon.into())))
            .collect();
        self
    }

    /// A color for each of a [`ToggleButtons`]' options while it's on, by value: `primary`,
    /// `success`, `warning`, `danger`, `info`, or `gray`.
    #[must_use]
    pub fn colors<V: Into<String>, C: Into<String>>(mut self, colors: impl IntoIterator<Item = (V, C)>) -> Self {
        self.option_colors = colors
            .into_iter()
            .map(|(value, color)| (value.into(), Value::String(color.into())))
            .collect();
        self
    }

    /// Give a select a search box. A [relationship](Self::relationship) select then searches the
    /// related table as the user types, unless it's [preloaded](Self::preload).
    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    /// Let users create a related row from a [relationship](Self::relationship) select, in a
    /// modal with these fields, and select it. The fields are validated and saved to the related
    /// table like a resource form's.
    ///
    /// ```ignore
    /// Select::make("category_id")
    ///     .relationship("categories", "name")
    ///     .create_option_form([TextInput::make("name").required(), TextInput::make("slug").required()])
    /// ```
    #[must_use]
    pub fn create_option_form(mut self, fields: impl IntoIterator<Item = impl Into<Field>>) -> Self {
        self.create_option_form = fields.into_iter().map(Into::into).collect();
        self
    }

    /// Keep a [relationship](Self::relationship) select's choices in a pivot table instead of a
    /// column, for a many-to-many relationship: `.relationship("collections", "name").pivot("collection_product")`
    /// saves a `collection_product` row with `product_id` and `collection_id` for each choice.
    /// Makes the select [multiple](Self::multiple). Name other key columns with
    /// [`pivot_keys`](Self::pivot_keys).
    #[must_use]
    pub fn pivot(mut self, table: impl Into<String>) -> Self {
        self.pivot = Some(crate::pivots::PivotSpec {
            table: table.into(),
            foreign_key: None,
            related_key: None,
        });
        self.multiple().searchable()
    }

    /// The pivot table's columns: the one pointing to this form's record, and the one pointing
    /// to the related row. By default, each table's singular name and `_id`.
    #[must_use]
    pub fn pivot_keys(mut self, foreign_key: impl Into<String>, related_key: impl Into<String>) -> Self {
        if let Some(pivot) = &mut self.pivot {
            pivot.foreign_key = Some(foreign_key.into());
            pivot.related_key = Some(related_key.into());
        }
        self
    }

    /// Send a searchable relationship select's options with the form, and search them in the
    /// browser: for related tables with a few hundred rows at most.
    #[must_use]
    pub fn preload(mut self) -> Self {
        self.preload = true;
        self
    }

    /// Take images only, and show them as previews.
    #[must_use]
    pub fn image(mut self) -> Self {
        if let Some(upload) = &mut self.upload {
            upload.image = true;
            if upload.accept.is_empty() {
                upload.accept = vec!["image/*".to_owned()];
            }
        }
        self
    }

    /// The file types a [`FileUpload`] takes: content types such as `application/pdf`, a group
    /// such as `image/*`, or extensions such as `.csv`.
    #[must_use]
    pub fn accepted_file_types<T: Into<String>>(mut self, types: impl IntoIterator<Item = T>) -> Self {
        if let Some(upload) = &mut self.upload {
            upload.accept = types.into_iter().map(Into::into).collect();
        }
        self
    }

    /// The largest file a [`FileUpload`] takes, in kilobytes.
    #[must_use]
    pub fn max_size(mut self, kilobytes: u64) -> Self {
        if let Some(upload) = &mut self.upload {
            upload.max_size = Some(kilobytes);
        }
        self
    }

    /// Validate the value with another rule, besides those the field adds itself:
    /// `.rule(Rule::integer())`.
    #[must_use]
    pub fn rule(mut self, rule: impl Into<Rule>) -> Self {
        self.extra_rules.push(rule.into());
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

    /// Show the field's value as a read-only input, which users can focus, select, and copy but not
    /// change. Like [`disabled`](Self::disabled) fields, read-only fields are never saved, whatever
    /// a request sends for them.
    #[must_use]
    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self.dehydrated = false;
        self
    }

    /// Focus the field when the form opens.
    #[must_use]
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }

    /// Text beside the field's label, such as "Optional", and an icon before it.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// A Heroicons name shown before the [hint](Self::hint), or alone, with the hint as its tooltip.
    #[must_use]
    pub fn hint_icon(mut self, icon: impl Into<String>) -> Self {
        self.hint_icon = Some(icon.into());
        self
    }

    /// A Heroicons name shown inside the input, at its start.
    #[must_use]
    pub fn prefix_icon(mut self, icon: impl Into<String>) -> Self {
        self.prefix_icon = Some(icon.into());
        self
    }

    /// A Heroicons name shown inside the input, at its end.
    #[must_use]
    pub fn suffix_icon(mut self, icon: impl Into<String>) -> Self {
        self.suffix_icon = Some(icon.into());
        self
    }

    /// Shape the text as it is typed: `9` is a digit, `a` a letter, `*` either, and anything else
    /// is typed for the user, as in `+20 999 999 9999` or `aa-9999`. The server checks that a filled
    /// value matches the mask too.
    #[must_use]
    pub fn mask(mut self, mask: impl Into<String>) -> Self {
        self.mask = Some(mask.into());
        self
    }

    /// The input's `autocomplete` attribute, which tells browsers and password managers what to
    /// fill in: `email`, `tel`, `one-time-code`, `off`, and so on.
    #[must_use]
    pub fn autocomplete(mut self, value: impl Into<String>) -> Self {
        self.autocomplete = Some(value.into());
        self
    }

    /// Let users copy a [`Repeater`]'s items.
    #[must_use]
    pub fn cloneable(mut self) -> Self {
        self.cloneable = true;
        self
    }

    /// A [`Repeater`] item's title, with `:name` placeholders filled from the item's fields, as
    /// `":name (:sku)"`. Collapsed items show it too.
    #[must_use]
    pub fn item_label(mut self, label: impl Into<String>) -> Self {
        self.item_label = Some(label.into());
        self
    }

    /// Show a [`Repeater`] as a table: a row per item, and a column per field.
    #[must_use]
    pub fn table(mut self) -> Self {
        self.table = true;
        self
    }

    /// Reject values another row of the resource's table already has.
    #[must_use]
    pub fn unique(mut self) -> Self {
        self.unique = true;
        self
    }

    /// Show the field (or layout) only while `field` has `value`, as
    /// `.visible_when("status", "published")`. While hidden it isn't validated or saved, so a
    /// required field is only required when it shows. A checkbox list matches when `value` is
    /// checked.
    #[must_use]
    pub fn visible_when(mut self, field: impl Into<String>, value: impl Into<Value>) -> Self {
        self.visible_when = Some(Condition::new(field, vec![value.into()], false, false));
        self
    }

    /// Show the field only while `field` has one of `values`.
    #[must_use]
    pub fn visible_when_in<V: Into<Value>>(
        mut self,
        field: impl Into<String>,
        values: impl IntoIterator<Item = V>,
    ) -> Self {
        let values = values.into_iter().map(Into::into).collect();
        self.visible_when = Some(Condition::new(field, values, false, false));
        self
    }

    /// Show the field only while `field` is filled in: not blank, not unchecked, not empty.
    #[must_use]
    pub fn visible_when_filled(mut self, field: impl Into<String>) -> Self {
        self.visible_when = Some(Condition::new(field, Vec::new(), true, false));
        self
    }

    /// Hide the field while `field` has `value`.
    #[must_use]
    pub fn hidden_when(mut self, field: impl Into<String>, value: impl Into<Value>) -> Self {
        self.visible_when = Some(Condition::new(field, vec![value.into()], false, true));
        self
    }

    /// Show only the options that belong to the value of `field`, as a city select that depends
    /// on the country. Give each value's options with [`options_when`](Self::options_when), or
    /// load them with [`relationship`](Self::relationship): the related table's column named like
    /// `field` holds the parent, unless [`depends_on_column`](Self::depends_on_column) names
    /// another. The selection clears when it no longer fits, and the server rejects an option of
    /// another parent.
    #[must_use]
    pub fn depends_on(mut self, field: impl Into<String>) -> Self {
        let field = field.into();
        if let Some(source) = &mut self.relationship
            && source.parent.is_none()
        {
            source.parent = Some(field.clone());
        }
        self.depends_on = Some(field);
        self
    }

    /// The related table's column that holds the parent, for a relationship select that
    /// [depends on](Self::depends_on) another field, as `parent_id`.
    #[must_use]
    pub fn depends_on_column(mut self, column: impl Into<String>) -> Self {
        if let Some(source) = &mut self.relationship {
            source.parent = Some(column.into());
        }
        self
    }

    /// The options to offer while the field this select [depends on](Self::depends_on) has
    /// `parent`, as `.options_when("EG", [("cairo", "Cairo"), ("alexandria", "Alexandria")])`.
    #[must_use]
    pub fn options_when<V: Into<String>, L: Into<String>>(
        mut self,
        parent: impl Into<String>,
        list: impl IntoIterator<Item = (V, L)>,
    ) -> Self {
        let parent = parent.into();
        self.options.extend(options(list).into_iter().map(|mut option| {
            option.parent = Some(parent.clone());
            option
        }));
        self
    }

    /// Send the form's state to the server as the field changes, to run its
    /// [`after_state_updated`](Self::after_state_updated) hook. Text inputs wait until the user
    /// stops typing; [`live_on_blur`](Self::live_on_blur) waits until they leave the field.
    #[must_use]
    pub fn live(mut self) -> Self {
        self.live = Some(Live::Change);
        self
    }

    /// Send the form's state to the server when the user leaves the field.
    #[must_use]
    pub fn live_on_blur(mut self) -> Self {
        self.live = Some(Live::Blur);
        self
    }

    /// Run `hook` on the server when this field changes, to change other fields: fill a slug from
    /// a name, or work out a total. Makes the field [live](Self::live) unless it already is.
    ///
    /// ```ignore
    /// TextInput::make("name").live_on_blur().after_state_updated(|state| {
    ///     if state.text("slug").is_none() {
    ///         let slug = state.text("name").unwrap_or_default().to_lowercase().replace(' ', "-");
    ///         state.set("slug", slug);
    ///     }
    /// })
    /// ```
    #[must_use]
    pub fn after_state_updated(mut self, hook: impl Fn(&mut FormState) + Send + Sync + 'static) -> Self {
        self.after_state_updated = Some(StateHook(std::sync::Arc::new(hook)));
        self.live.get_or_insert(Live::Change);
        self
    }

    /// Run the field's `after_state_updated` hook, if it has one.
    pub(crate) fn update_state(&self, state: &mut FormState) {
        if let Some(StateHook(hook)) = &self.after_state_updated {
            hook(state);
        }
    }

    /// Whether the field shows for `data`.
    pub(crate) fn shows_for(&self, data: &serde_json::Map<String, Value>) -> bool {
        self.visible_when
            .as_ref()
            .is_none_or(|condition| condition.matches(data))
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
        let mut source = OptionsSource::new(table, title);
        source.parent = self.depends_on.clone();
        self.relationship = Some(source);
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
        if let Some(spec) = self.has_one.clone() {
            self.mark_has_one(&spec);
        }
        self
    }

    /// Save a layout's fields to a related row instead of the record's own columns, for a
    /// one-to-one relationship: `Section::make("SEO").has_one("product_seo")` keeps
    /// `meta_title` and the section's other fields in the `product_seo` row whose `product_id` is
    /// the record's key, and creates that row when it's missing. Name another key column with
    /// [`has_one_key`](Self::has_one_key).
    ///
    /// The fields keep their names in the form, so they must not share one with the record's
    /// own fields.
    #[must_use]
    pub fn has_one(mut self, table: impl Into<String>) -> Self {
        let spec = crate::has_one::HasOneSpec {
            table: table.into(),
            foreign_key: None,
        };
        self.mark_has_one(&spec);
        self
    }

    /// The related table's column that points to the record. By default, the record table's
    /// singular name and `_id`.
    #[must_use]
    pub fn has_one_key(mut self, foreign_key: impl Into<String>) -> Self {
        if let Some(mut spec) = self.has_one.clone() {
            spec.foreign_key = Some(foreign_key.into());
            self.mark_has_one(&spec);
        }
        self
    }

    fn mark_has_one(&mut self, spec: &crate::has_one::HasOneSpec) {
        self.has_one = Some(spec.clone());
        for child in &mut self.children {
            child.mark_has_one(spec);
        }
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

    /// A [`Callout`]'s or [`Text`]'s color: `info` (the default for callouts), `success`,
    /// `warning`, `danger`, `gray`, or `primary`.
    #[must_use]
    pub fn color(self, color: impl Into<String>) -> Self {
        self.prop("color", color.into())
    }

    /// Keep the open tab in the address, as `?tab=pricing`, so reloading or sharing the link opens
    /// it again.
    #[must_use]
    pub fn persist_tab_in_query_string(self) -> Self {
        self.persist_tab_in_query_string_as("tab")
    }

    /// Keep the open tab in the address under `key`, for a page with more than one set of tabs.
    #[must_use]
    pub fn persist_tab_in_query_string_as(self, key: impl Into<String>) -> Self {
        self.prop("persistTab", key.into())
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

    /// The steps of a [`Wizard`], each made with [`Step::make`].
    #[must_use]
    pub fn steps(self, steps: impl IntoIterator<Item = impl Into<Field>>) -> Self {
        self.schema(steps)
    }

    /// Let users go to any step of a wizard, such as on an edit page, not only the next one.
    #[must_use]
    pub fn skippable(mut self) -> Self {
        self.skippable = true;
        self
    }

    /// An icon by a wizard step's label: a Heroicons outline name, as in navigation.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub(crate) fn collect_leaves<'a>(
        &'a self,
        editing: bool,
        data: Option<&serde_json::Map<String, Value>>,
        leaves: &mut Vec<&'a Field>,
    ) {
        if editing && self.hidden_on_edit {
            return;
        }
        if data.is_some_and(|data| !self.shows_for(data)) {
            return;
        }
        if self.kind.is_layout() {
            for child in &self.children {
                child.collect_leaves(editing, data, leaves);
            }
        } else {
            leaves.push(self);
        }
    }

    /// This field and those inside it, through repeaters and builder blocks, that are morph-to
    /// selects.
    pub(crate) fn morph_selects(&self) -> Vec<&Field> {
        let mut found = Vec::new();
        if self.kind == FieldKind::MorphToSelect {
            found.push(self);
        }
        for child in self
            .children
            .iter()
            .chain(self.blocks.iter().flat_map(|block| block.children.iter()))
        {
            found.extend(child.morph_selects());
        }
        found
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
        if self.loads_remotely() && !options.contains_key(&self.name) {
            value["remote"] = json!(true);
        }
        if self.kind == FieldKind::MorphToSelect {
            let types: Vec<Value> = self
                .morph_types
                .iter()
                .map(|morph| {
                    json!({
                        "value": morph.table,
                        "label": morph.resolved_label(),
                        "options": options.get(&morph.options_key(&self.name)).cloned().unwrap_or_default(),
                    })
                })
                .collect();
            value["morphTypes"] = Value::Array(types);
        }
        if self.relationship.is_some() && !self.create_option_form.is_empty() {
            let fields: Vec<Value> = self
                .create_option_form
                .iter()
                .filter_map(|field| field.to_json(false, options))
                .collect();
            value["createOptionForm"] = json!({ "columns": 1, "fields": fields });
        }
        if !self.blocks.is_empty() || self.kind == FieldKind::Builder {
            let blocks: Vec<Value> = self
                .blocks
                .iter()
                .map(|block| block.to_json(editing, options))
                .collect();
            value["blocks"] = Value::Array(blocks);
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

    /// The kinds of block a [`Builder`] offers.
    #[must_use]
    pub fn blocks(mut self, blocks: impl IntoIterator<Item = Block>) -> Self {
        self.blocks = blocks.into_iter().collect();
        self
    }

    /// The buttons a [`RichEditor`]'s toolbar shows, in order: any of `bold`, `italic`,
    /// `underline`, `strike`, `link`, `h2`, `h3`, `blockquote`, `bulletList`, `orderedList`,
    /// `codeBlock`, `undo`, and `redo`. All of them by default.
    #[must_use]
    pub fn toolbar_buttons<B: Into<String>>(mut self, buttons: impl IntoIterator<Item = B>) -> Self {
        self.toolbar_buttons = Some(buttons.into_iter().map(Into::into).collect());
        self
    }

    /// The submitted value, made safe to store: a rich editor's HTML keeps only formatting, inside
    /// repeater items and builder blocks too, and a builder keeps only blocks of its kinds.
    pub(crate) fn clean(&self, value: Value) -> Value {
        match (self.kind, value) {
            (FieldKind::RichEditor, Value::String(html)) => {
                let cleaned = clean_html(&html);
                if html_is_blank(&cleaned) {
                    Value::Null
                } else {
                    Value::String(cleaned)
                }
            }
            (FieldKind::Repeater, Value::Array(items)) => {
                let form = Form::make().schema(self.children.clone());
                Value::Array(
                    items
                        .into_iter()
                        .map(|item| match item {
                            Value::Object(mut item) => {
                                form.clean(&mut item);
                                Value::Object(item)
                            }
                            other => other,
                        })
                        .collect(),
                )
            }
            (FieldKind::Builder, Value::Array(items)) => Value::Array(
                items
                    .into_iter()
                    .map(|item| {
                        // Items of no known block are left for validation to refuse.
                        let Some((kind, block)) = item.get("type").and_then(Value::as_str).and_then(|kind| {
                            Some((kind.to_owned(), self.blocks.iter().find(|block| block.name == kind)?))
                        }) else {
                            return item;
                        };
                        let mut data = match item.get("data") {
                            Some(Value::Object(data)) => data.clone(),
                            _ => Map::new(),
                        };
                        let form = Form::make().schema(block.children.clone());
                        // Only the block's own fields are kept.
                        let names: Vec<&str> = form.visible(false).map(|field| field.name()).collect();
                        data.retain(|key, _| names.contains(&key.as_str()));
                        form.clean(&mut data);
                        json!({ "type": kind, "data": data })
                    })
                    .collect(),
            ),
            (_, value) => value,
        }
    }

    /// A component that holds no value, named `name`.
    pub(crate) fn new_decoration(kind: FieldKind, name: impl Into<String>) -> Self {
        let mut field = Self::new(name, kind);
        field.dehydrated = false;
        field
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
            FieldKind::Password | FieldKind::Hidden | FieldKind::Placeholder | FieldKind::MorphToSelect => return None,
            FieldKind::Entry => return Some(self.clone()),
            kind if kind.is_decoration() => return Some(self.clone()),
            kind if kind.is_layout() => {
                let mut layout = self.clone();
                layout.children = self.children.iter().filter_map(Field::to_entry).collect();
                // A view page shows a wizard's steps one under another, as sections.
                match kind {
                    FieldKind::Wizard => {
                        layout.kind = FieldKind::Grid;
                        layout.columns = Some(1);
                    }
                    FieldKind::Step => layout.kind = FieldKind::Section,
                    _ => {}
                }
                return Some(layout);
            }
            FieldKind::Toggle | FieldKind::Checkbox => EntryFormat::Boolean,
            FieldKind::Date => EntryFormat::Date,
            FieldKind::DateTime => EntryFormat::DateTime,
            FieldKind::ColorPicker => EntryFormat::Color,
            FieldKind::MarkdownEditor => EntryFormat::Markdown,
            FieldKind::RichEditor => EntryFormat::Html,
            FieldKind::Builder => EntryFormat::Blocks,
            FieldKind::CheckboxList | FieldKind::TagsInput => EntryFormat::List,
            FieldKind::ToggleButtons if self.multiple => EntryFormat::List,
            FieldKind::KeyValue => EntryFormat::KeyValue,
            FieldKind::Repeater => EntryFormat::Repeatable,
            FieldKind::FileUpload => {
                let upload = self.upload.as_ref().expect("a file upload has an upload spec");
                if upload.image {
                    EntryFormat::Image {
                        disk: upload.disk.clone(),
                        circular: false,
                        size: 96,
                    }
                } else {
                    EntryFormat::Files {
                        disk: upload.disk.clone(),
                    }
                }
            }
            FieldKind::Custom => EntryFormat::Custom {
                component: self.component.clone().unwrap_or_default(),
            },
            _ => EntryFormat::Text,
        };
        let mut entry = self.clone();
        entry.kind = FieldKind::Entry;
        entry.entry = Some(EntrySpec::new(format).with_props(self.props.clone()));
        entry.required = false;
        entry.dehydrated = false;
        entry.default = None;
        entry.children = self.children.iter().filter_map(Field::to_entry).collect();
        entry.blocks = self.blocks.iter().map(Block::to_entry).collect();
        Some(entry)
    }

    /// The empty value of a field without a default.
    pub(crate) fn empty_value(&self) -> Value {
        if let Some(default) = &self.default {
            return default.clone();
        }
        match self.kind {
            FieldKind::CheckboxList | FieldKind::TagsInput | FieldKind::Repeater | FieldKind::Builder => json!([]),
            FieldKind::FileUpload | FieldKind::Select | FieldKind::ToggleButtons if self.is_json() => json!([]),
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
            // Each item of a multiple select is checked in `Form::rules`.
            FieldKind::Select if self.multiple => rules.push(Rule::list()),
            FieldKind::Select if self.relationship.is_some() => {
                let source = self.relationship.as_ref().expect("checked above");
                rules.push(source.exists_rule());
            }
            // Each button of multiple toggle buttons is checked in `Form::rules`.
            FieldKind::ToggleButtons if self.multiple => rules.push(Rule::list()),
            FieldKind::Select | FieldKind::Radio | FieldKind::ToggleButtons if !self.options.is_empty() => {
                rules.push(Rule::one_of(self.options.iter().map(|option| option.value.clone())));
            }
            FieldKind::CodeEditor if self.language.as_deref() == Some("json") => rules.push(Rule::json()),
            FieldKind::OneTimeCode => rules.push(Rule::digits(self.length.unwrap_or(6))),
            FieldKind::MorphToSelect => rules.push(Rule::custom(MorphRule(self.morph_types.clone()))),
            FieldKind::ColorPicker => rules.push(Rule::hex_color()),
            FieldKind::CheckboxList | FieldKind::TagsInput | FieldKind::Repeater | FieldKind::Builder => {
                rules.push(Rule::list());
            }
            FieldKind::FileUpload if self.is_json() => rules.push(Rule::list()),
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
        if self.unique
            && let Some(spec) = &self.has_one
        {
            // The related row is found by its key column, so the record's own row is skipped.
            let unique =
                Rule::unique_in::<String>(spec.table.clone(), self.name.clone()).ignore_column(spec.foreign_key(table));
            rules.push(match ignore_id.and_then(crate::record::key_value) {
                Some(id) => unique.ignore(id).into(),
                None => unique.into(),
            });
        } else if self.unique {
            let unique = Rule::unique_in::<String>(table.to_owned(), self.name.clone());
            rules.push(match ignore_id.and_then(crate::record::key_value) {
                Some(id) => unique.ignore(id).into(),
                None => unique.into(),
            });
        }
        if let Some(mask) = &self.mask {
            rules.push(Rule::regex(mask_pattern(mask)).expect("a mask's pattern is valid"));
        }
        rules.extend(self.extra_rules.iter().cloned());
        rules
    }
}

/// Where a [`FileUpload`] stores its files, and which files it takes.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UploadSpec {
    #[serde(skip)]
    pub(crate) disk: String,
    #[serde(skip)]
    pub(crate) directory: String,
    pub(crate) multiple: bool,
    pub(crate) image: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) accept: Vec<String>,
    /// The largest file, in kilobytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) max_size: Option<u64>,
}

/// Uploads files to a storage disk; the column holds each file's path. Files go to the `public`
/// disk unless you pick another with [`disk`](Field::disk):
///
/// ```ignore
/// FileUpload::make("image").image().directory("products").max_size(2048)
/// FileUpload::make("attachments").multiple().accepted_file_types(["application/pdf"]).max_items(5)
/// ```
///
/// The browser uploads each file as soon as it's chosen, and the form saves its path. A path is
/// only saved when this form uploaded it in the same session, or when the record already had
/// it, and saving deletes the files the new value no longer holds.
pub struct FileUpload;

impl FileUpload {
    pub fn make(name: impl Into<String>) -> Field {
        let mut field = Field::new(name, FieldKind::FileUpload);
        field.upload = Some(UploadSpec {
            disk: "public".to_owned(),
            directory: String::new(),
            multiple: false,
            image: false,
            accept: Vec::new(),
            max_size: None,
        });
        field
    }
}

/// A field drawn by your own React component, registered in the browser under `component` with
/// `registerField` (or a plugin's `fields`). It receives the field, its value, and an `onChange`;
/// pass it settings with [`prop`](Field::prop):
///
/// ```ignore
/// CustomField::make("rating", "star-rating").prop("max", 5).required()
/// ```
///
/// The value is saved as submitted: a number, text, `true` or `false`, or JSON text for a list
/// or object. Validate it with [`rule`](Field::rule), [`min_value`](Field::min_value), and the
/// other rule modifiers.
pub struct CustomField;

impl CustomField {
    pub fn make(name: impl Into<String>, component: impl Into<String>) -> Field {
        let mut field = Field::new(name, FieldKind::Custom);
        field.component = Some(component.into());
        field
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
    /// Add a button to a [`password`](Self::password) field that shows and hides what was typed.
    #[must_use]
    fn revealable(self) -> Self;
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

    fn revealable(mut self) -> Self {
        self.revealable = true;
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

/// A select that picks rows of a related table from a modal with a searchable, paginated table:
/// `TableSelect::make("product_id").relationship("products", "name").table_columns([("sku", "SKU")])`.
/// Chain [`multiple`](Field::multiple) to pick several.
pub struct TableSelect;

impl TableSelect {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Select).searchable()
    }
}

/// A range slider for a number, from 0 to 100 in steps of 1 unless
/// [`min_value`](Field::min_value), [`max_value`](Field::max_value), and [`step`](Field::step) say
/// otherwise.
pub struct Slider;

impl Slider {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Slider)
            .min_value(0.0)
            .max_value(100.0)
            .step(1.0)
    }
}

/// A row of buttons for one of [`options`](Field::options), with [`icons`](Field::icons) and
/// [`colors`](Field::colors); several with [`multiple`](Field::multiple), stored as a JSON list.
pub struct ToggleButtons;

impl ToggleButtons {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::ToggleButtons)
    }
}

/// Code in a monospace editor with line numbers, where Tab indents. Name the
/// [`language`](Field::language): a `json` editor only takes valid JSON.
pub struct CodeEditor;

impl CodeEditor {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::CodeEditor).rows(8)
    }
}

/// A one-time code such as a verification code: a box per digit, filled from a paste or the
/// phone's suggestion. Takes exactly [`length`](Field::length) digits, 6 by default.
pub struct OneTimeCodeInput;

impl OneTimeCodeInput {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::OneTimeCode)
            .length(6)
            .autocomplete("one-time-code")
    }
}

/// A row of any of several tables, as a comment's subject that may be a product or a customer:
/// users pick the table, then the row. The value is `{ "type": "products", "id": 3 }`, stored in
/// the `{name}_type` and `{name}_id` columns (in a repeater item, as the object itself).
///
/// ```ignore
/// MorphToSelect::make("subject").types([
///     MorphType::make("products").title_attribute("name"),
///     MorphType::make("customers").title_attribute("name").label("Customer"),
/// ])
/// ```
pub struct MorphToSelect;

impl MorphToSelect {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::MorphToSelect)
    }
}

/// One of the tables a [`MorphToSelect`] picks a row of. Its type, stored in the `_type` column,
/// is the table's name.
#[derive(Clone, Debug)]
pub struct MorphType {
    pub(crate) table: String,
    title: String,
    key: String,
    label: Option<String>,
}

impl MorphType {
    pub fn make(table: impl Into<String>) -> Self {
        Self {
            table: table.into(),
            title: "name".into(),
            key: "id".into(),
            label: None,
        }
    }

    /// The column that labels each row: `name` by default.
    #[must_use]
    pub fn title_attribute(mut self, column: impl Into<String>) -> Self {
        self.title = column.into();
        self
    }

    /// The table's integer key column, when it isn't `id`.
    #[must_use]
    pub fn key(mut self, column: impl Into<String>) -> Self {
        self.key = column.into();
        self
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub(crate) fn resolved_label(&self) -> String {
        self.label
            .clone()
            .unwrap_or_else(|| crate::headline(&crate::singular(&self.table)))
    }

    pub(crate) fn source(&self) -> OptionsSource {
        let mut source = OptionsSource::new(self.table.clone(), self.title.clone());
        source.key = self.key.clone();
        source
    }

    fn options_key(&self, field: &str) -> String {
        format!("{field}@{}", self.table)
    }
}

/// A column of a [`TableSelect`]'s modal.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct TableSelectColumn {
    pub(crate) name: String,
    label: String,
}

/// A morph-to select's value has a known type and the id of one of its rows.
struct MorphRule(Vec<MorphType>);

impl laravel::validation::ValidationRule for MorphRule {
    async fn validate(&self, field: &laravel::validation::Field<'_>) -> Result<(), laravel::validation::RuleError> {
        use laravel::validation::InputValue;
        let Some(value) = field.value.filter(|value| !value.is_null()) else {
            return Ok(());
        };
        let invalid = || field.reject("The selected :attribute is invalid.");
        let kind = match value.get("type") {
            Some(InputValue::String(kind)) => kind.as_str(),
            _ => return Err(invalid()),
        };
        let Some(morph) = self.0.iter().find(|morph| morph.table == kind) else {
            return Err(invalid());
        };
        let id = match value.get("id") {
            Some(InputValue::Number(number)) => number.as_i64(),
            Some(InputValue::String(text)) => text.trim().parse().ok(),
            _ => None,
        };
        let Some(id) = id else {
            return Err(field.reject("The :attribute field is required."));
        };
        let found = crate::record::table(&morph.table)
            .filter(laravel::db::col(morph.key.clone()).eq(id))
            .count()
            .await?;
        if found == 0 {
            return Err(invalid());
        }
        Ok(())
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

/// Formatted text, edited with a toolbar and stored as HTML. PolyPanel keeps only formatting when
/// saving: headings, paragraphs, bold and italic text, links, lists, quotes, and code.
pub struct RichEditor;

impl RichEditor {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::RichEditor).column_span_full()
    }
}

/// Content built from [`Block`]s of different kinds, each with its own fields, stored as a JSON
/// list of `{ "type": "heading", "data": { … } }` objects.
pub struct Builder;

impl Builder {
    pub fn make(name: impl Into<String>) -> Field {
        Field::new(name, FieldKind::Builder).column_span_full()
    }
}

/// One kind of block a [`Builder`] offers: `Block::make("heading").icon("bars-3").schema([..])`.
#[derive(Clone, Debug)]
pub struct Block {
    pub(crate) name: String,
    label: Option<String>,
    icon: Option<String>,
    columns: u8,
    pub(crate) children: Vec<Field>,
}

impl Block {
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: None,
            icon: None,
            columns: 1,
            children: Vec::new(),
        }
    }

    /// The name in the "Add block" menu and on each block. Defaults to the headline of its name.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// A [Heroicon](https://heroicons.com) name, shown in the menu and on each block.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The number of grid columns the block's fields lay out in, from 1 (the default) to 4.
    #[must_use]
    pub fn columns(mut self, columns: u8) -> Self {
        self.columns = columns.clamp(1, 4);
        self
    }

    /// The block's fields, as a form's.
    #[must_use]
    pub fn schema(mut self, fields: impl IntoIterator<Item = impl Into<Field>>) -> Self {
        self.children = fields.into_iter().map(Into::into).collect();
        self
    }

    pub(crate) fn resolved_label(&self) -> String {
        self.label.clone().unwrap_or_else(|| crate::headline(&self.name))
    }

    fn to_json(&self, editing: bool, options: &std::collections::HashMap<String, Vec<SelectOption>>) -> Value {
        let schema: Vec<Value> = self
            .children
            .iter()
            .filter_map(|child| child.to_json(editing, options))
            .collect();
        json!({
            "name": self.name,
            "label": self.resolved_label(),
            "icon": self.icon,
            "columns": self.columns,
            "schema": schema,
        })
    }

    fn to_entry(&self) -> Self {
        let mut block = self.clone();
        block.children = self.children.iter().filter_map(Field::to_entry).collect();
        block
    }
}

/// HTML with only formatting left: the tags and attributes the rich editor makes, with links
/// limited to web and mail addresses and opened without access to the page.
/// Whether cleaned rich text has no words in it, as `<p><br></p>` or `<p>&nbsp;</p>`.
fn html_is_blank(html: &str) -> bool {
    let mut text = String::new();
    let mut in_tag = false;
    for character in html.chars() {
        match character {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(character),
            _ => {}
        }
    }
    text.replace("&nbsp;", " ").replace('\u{a0}', " ").trim().is_empty()
}

pub(crate) fn clean_html(html: &str) -> String {
    ammonia::Builder::default()
        .tags(std::collections::HashSet::from([
            "p",
            "br",
            "strong",
            "b",
            "em",
            "i",
            "u",
            "s",
            "strike",
            "del",
            "a",
            "h2",
            "h3",
            "ul",
            "ol",
            "li",
            "blockquote",
            "pre",
            "code",
        ]))
        .tag_attributes(std::collections::HashMap::from([(
            "a",
            std::collections::HashSet::from(["href"]),
        )]))
        .generic_attributes(std::collections::HashSet::new())
        .url_schemes(std::collections::HashSet::from(["http", "https", "mailto"]))
        .link_rel(Some("noopener noreferrer nofollow"))
        .clean(html)
        .to_string()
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

/// A component that shows something and holds no value, named after `text` so it has a stable key.
fn decoration(kind: FieldKind, text: &str) -> Field {
    let key: String = crate::slug(text).chars().take(40).collect();
    let mut field = Field::new(format!("{}-{key}", format!("{kind:?}").to_lowercase()), kind);
    field.dehydrated = false;
    field.column_span_full()
}

/// A colored box with a heading, and optionally a [description](Field::description), an
/// [icon](Field::icon), and a [color](Field::color): `info` unless set.
pub struct Callout;

impl Callout {
    pub fn make(heading: impl Into<String>) -> Field {
        let heading = heading.into();
        let mut field = decoration(FieldKind::Callout, &heading).color("info");
        field.label = Some(heading);
        field
    }
}

/// A line of text, optionally in a [color](Field::color).
pub struct Text;

impl Text {
    pub fn make(content: impl Into<String>) -> Field {
        let content = content.into();
        decoration(FieldKind::TextBlock, &content).content(content)
    }
}

/// HTML you write, such as instructions with links. Scripts, event handlers, styles, and anything
/// else unsafe are removed with [ammonia](https://docs.rs/ammonia) before it reaches the page.
pub struct Html;

impl Html {
    pub fn make(html: impl AsRef<str>) -> Field {
        let html = ammonia::clean(html.as_ref());
        decoration(FieldKind::Html, &html).content(html)
    }
}

/// An image from a URL, with its alternative text.
pub struct Image;

impl Image {
    pub fn make(url: impl Into<String>, alt: impl Into<String>) -> Field {
        let alt = alt.into();
        decoration(FieldKind::Image, &alt)
            .prop("src", url.into())
            .prop("alt", alt)
            .prop("height", 160)
    }
}

/// A heading for when there's nothing to show, with an optional [description](Field::description)
/// and [icon](Field::icon).
pub struct EmptyState;

impl EmptyState {
    pub fn make(heading: impl Into<String>) -> Field {
        let heading = heading.into();
        let mut field = decoration(FieldKind::EmptyState, &heading);
        field.label = Some(heading);
        field
    }
}

/// Components side by side, sharing the row's width and wrapping on narrow screens.
pub struct Flex;

impl Flex {
    pub fn make() -> Field {
        layout(FieldKind::Flex, None).column_span_full()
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

/// A form in steps, each made with [`Step::make`] and passed to [`Field::steps`]. Each step's
/// fields are checked on the server before the next step shows, and the form's submit button
/// shows on the last step.
///
/// ```ignore
/// Wizard::make().steps([
///     Step::make("Details").schema([TextInput::make("name").required()]),
///     Step::make("Pricing").schema([TextInput::make("price").numeric().required()]),
/// ])
/// ```
pub struct Wizard;

impl Wizard {
    pub fn make() -> Field {
        layout(FieldKind::Wizard, None).column_span_full()
    }
}

/// One step of a [`Wizard`], with a label, an optional [description](Field::description) and
/// [icon](Field::icon), and its own grid.
pub struct Step;

impl Step {
    pub fn make(label: impl Into<String>) -> Field {
        layout(FieldKind::Step, Some(label.into()))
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
        self.leaves(editing, None)
    }

    /// The field at a dotted path through repeaters and builder blocks, such as `variants.image` for
    /// the `image` field of a repeater's items, or `content.gallery.image` for the `image` field of
    /// a builder's `gallery` blocks. A plain name is a top-level field.
    pub(crate) fn field_at(&self, editing: bool, path: &str) -> Option<&Field> {
        let mut segments = path.split('.');
        let mut fields: Vec<&Field> = self.visible(editing).collect();
        loop {
            let name = segments.next()?;
            let field = fields.into_iter().find(|field| field.name() == name)?;
            let children = match field.kind {
                FieldKind::Repeater => &field.children,
                FieldKind::Builder => {
                    let Some(kind) = segments.clone().next() else {
                        return Some(field);
                    };
                    segments.next();
                    &field.blocks.iter().find(|block| block.name == kind)?.children
                }
                _ => return segments.next().is_none().then_some(field),
            };
            if segments.clone().next().is_none() {
                return Some(field);
            }
            fields = Vec::new();
            for child in children {
                child.collect_leaves(editing, None, &mut fields);
            }
        }
    }

    /// The fields that show for `data`: those whose conditions (and their layouts') hold.
    pub(crate) fn active(&self, editing: bool, data: &serde_json::Map<String, Value>) -> std::vec::IntoIter<&Field> {
        self.leaves(editing, Some(data))
    }

    fn leaves(&self, editing: bool, data: Option<&serde_json::Map<String, Value>>) -> std::vec::IntoIter<&Field> {
        let mut leaves = Vec::new();
        for field in &self.fields {
            field.collect_leaves(editing, data, &mut leaves);
        }
        leaves.into_iter()
    }

    /// Remove the values of fields hidden by their conditions from `data`, inside repeater items
    /// too, so they are left as they are on edit and get their defaults on create.
    pub(crate) fn clear_hidden(&self, editing: bool, data: &mut serde_json::Map<String, Value>) {
        let active: Vec<String> = self.active(editing, data).map(|field| field.name.clone()).collect();
        for field in self.visible(editing) {
            if !active.contains(&field.name) {
                data.remove(&field.name);
            } else if field.kind == FieldKind::Repeater
                && let Some(Value::Array(items)) = data.get_mut(&field.name)
            {
                let item_form = Form::make().schema(field.children.clone());
                for item in items {
                    if let Value::Object(item) = item {
                        item_form.clear_hidden(false, item);
                    }
                }
            } else if field.kind == FieldKind::Builder
                && let Some(Value::Array(items)) = data.get_mut(&field.name)
            {
                for item in items {
                    let kind = item.get("type").and_then(Value::as_str).unwrap_or_default().to_owned();
                    let block = field.blocks.iter().find(|block| block.name == kind);
                    if let (Some(block), Some(Value::Object(data))) = (block, item.get_mut("data")) {
                        Form::make().schema(block.children.clone()).clear_hidden(false, data);
                    }
                }
            }
        }
    }

    pub(crate) async fn to_json(&self, editing: bool) -> laravel::Result<Value> {
        self.schema_json(editing, true).await
    }

    /// Make `data` safe to store, as [`Field::clean`] does for each field.
    pub(crate) fn clean(&self, data: &mut serde_json::Map<String, Value>) {
        for field in self.visible(false) {
            // In place, so the keys keep their order.
            if let Some(value) = data.get_mut(&field.name) {
                *value = field.clean(value.take());
            }
        }
    }

    /// A form of the fields in a wizard's steps up to and including the step named `step`,
    /// among those that show for `data`, to check them before the next step; `None` when the form
    /// has no wizard with that step.
    pub(crate) fn up_to_step(&self, step: &str, editing: bool, data: &serde_json::Map<String, Value>) -> Option<Form> {
        fn find(fields: &[Field], kind: FieldKind) -> Option<&Field> {
            fields.iter().find_map(|field| {
                if field.kind == kind {
                    Some(field)
                } else if field.kind.is_layout() {
                    find(&field.children, kind)
                } else {
                    None
                }
            })
        }
        let wizard = find(&self.fields, FieldKind::Wizard)?;
        let steps: Vec<&Field> = wizard
            .children
            .iter()
            .filter(|child| !(editing && child.hidden_on_edit) && child.shows_for(data))
            .collect();
        let end = steps.iter().position(|child| child.name == step)?;
        Some(Form::make().schema(steps[..=end].iter().map(|child| (*child).clone())))
    }

    /// The form's schema with every relationship select's options, for forms that have no
    /// options route to search, such as an action's.
    pub(crate) async fn to_json_preloaded(&self) -> laravel::Result<Value> {
        self.schema_json(false, false).await
    }

    async fn schema_json(&self, editing: bool, remote: bool) -> laravel::Result<Value> {
        let mut options = std::collections::HashMap::new();
        for field in self.visible(editing) {
            if let Some(source) = &field.relationship
                && !(remote && field.loads_remotely())
            {
                options.insert(field.name.clone(), source.load().await?);
            }
            // Each table of a morph-to select, in repeaters and blocks too.
            for morph in field.morph_selects() {
                for kind in &morph.morph_types {
                    options.insert(kind.options_key(&morph.name), kind.source().load().await?);
                }
            }
            // The selects of a create option form, too.
            for child in Form::make().schema(field.create_option_form.clone()).visible(false) {
                if let Some(source) = &child.relationship {
                    options.insert(child.name.clone(), source.load().await?);
                }
            }
        }
        let fields: Vec<Value> = self
            .fields
            .iter()
            .filter_map(|field| field.to_json(editing, &options))
            .collect();
        Ok(json!({ "columns": self.columns, "fields": fields }))
    }

    /// The rules of the fields that show for `data`.
    pub(crate) fn rules(&self, table: &str, editing: Option<&Value>, data: &serde_json::Map<String, Value>) -> Rules {
        let mut rules = Rules::new();
        for field in self.active(editing.is_some(), data).filter(|field| field.dehydrated) {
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
                FieldKind::Select if field.multiple => {
                    let each = match &field.relationship {
                        Some(source) => source.exists_rule(),
                        None => Rule::one_of(field.options.iter().map(|option| option.value.clone())),
                    };
                    rules = rules.each_value(field.name.clone(), [each]);
                }
                FieldKind::ToggleButtons if field.multiple => {
                    let values = field.options.iter().map(|option| option.value.clone());
                    rules = rules.each_value(field.name.clone(), [Rule::one_of(values)]);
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
        collect(
            self.rules(table, editing, input).validate(input).await,
            "",
            &mut invalid,
        )?;

        for repeater in self
            .active(editing.is_some(), input)
            .filter(|field| field.kind == FieldKind::Repeater)
        {
            let Some(Value::Array(items)) = input.get(&repeater.name) else {
                continue;
            };
            let item_form = Form::make().schema(repeater.children.clone());
            for (index, item) in items.iter().enumerate() {
                let Value::Object(item) = item else { continue };
                collect(
                    item_form.rules(table, None, item).validate(item).await,
                    &format!("{}.{index}.", repeater.name),
                    &mut invalid,
                )?;
            }
        }

        for builder in self
            .active(editing.is_some(), input)
            .filter(|field| field.kind == FieldKind::Builder)
        {
            let Some(Value::Array(items)) = input.get(&builder.name) else {
                continue;
            };
            for (index, item) in items.iter().enumerate() {
                let kind = item.get("type").and_then(Value::as_str).unwrap_or_default();
                let Some(block) = builder.blocks.iter().find(|block| block.name == kind) else {
                    invalid.add(
                        format!("{}.{index}", builder.name),
                        "This block is not one of the builder's.",
                    );
                    continue;
                };
                let data = match item.get("data") {
                    Some(Value::Object(data)) => data.clone(),
                    _ => Map::new(),
                };
                collect(
                    Form::make()
                        .schema(block.children.clone())
                        .rules(table, None, &data)
                        .validate(&data)
                        .await,
                    &format!("{}.{index}.data.", builder.name),
                    &mut invalid,
                )?;
            }
        }

        // A dependent select's option has to belong to the parent field's value.
        for field in self.active(editing.is_some(), input) {
            let Some(parent_field) = &field.depends_on else {
                continue;
            };
            let Some(value) = input.get(&field.name).filter(|value| is_filled(value)) else {
                continue;
            };
            let parent = input.get(parent_field).unwrap_or(&Value::Null);
            let values = match value {
                Value::Array(items) => items.clone(),
                other => vec![other.clone()],
            };
            let mut belongs = true;
            for value in &values {
                belongs &= match &field.relationship {
                    Some(source) => source.belongs_to(value, parent).await?,
                    // An option that doesn't exist at all is the `one_of` rule's error.
                    None => {
                        let matching = field.options.iter().filter(|option| same(&json!(option.value), value));
                        let mut matching = matching.peekable();
                        matching.peek().is_none() || matching.any(|option| same(&json!(option.parent), parent))
                    }
                };
            }
            if !belongs {
                let label = field.resolved_label().to_lowercase();
                invalid.add(field.name.clone(), format!("The selected {label} is invalid."));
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

/// The pattern a masked value has to match: `9` a digit, `a` a letter, `*` either, and any other
/// character itself.
fn mask_pattern(mask: &str) -> String {
    let mut pattern = String::from("^");
    for character in mask.chars() {
        match character {
            '9' => pattern.push_str("[0-9]"),
            'a' => pattern.push_str("[A-Za-z]"),
            '*' => pattern.push_str("[A-Za-z0-9]"),
            other => {
                let mut buffer = [0; 4];
                pattern.push_str(&regex_escape(other.encode_utf8(&mut buffer)));
            }
        }
    }
    pattern.push('$');
    pattern
}

fn regex_escape(text: &str) -> String {
    text.chars()
        .flat_map(|character| {
            let special = "\\.+*?()|[]{}^$-".contains(character);
            special.then_some('\\').into_iter().chain(std::iter::once(character))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn html_components_are_cleaned_of_anything_unsafe() {
        let html = Html::make(
            r#"<p onclick="steal()">Hi <a href="javascript:steal()">there</a> <a href="https://example.com">link</a></p><script>steal()</script><img src=x onerror="steal()"><style>p{}</style>"#,
        );
        let content = html.content.clone().unwrap();
        assert!(
            !content.contains("steal") && !content.contains("<script") && !content.contains("<style"),
            "{content}"
        );
        assert!(content.contains(r#"<a href="https://example.com""#), "{content}");
        assert!(!html.dehydrated);
        assert!(html.kind.is_decoration());
    }

    #[test]
    fn components_that_only_show_something_keep_their_settings() {
        let callout = Callout::make("Heads up").description("Read this.").color("danger");
        let json = callout.to_json(false, &std::collections::HashMap::new()).unwrap();
        assert_eq!(json["kind"], "callout");
        assert_eq!(json["label"], "Heads up");
        assert_eq!(json["props"]["color"], "danger");
        assert!(!callout.dehydrated);
        // They show on view pages as they are.
        assert_eq!(callout.to_entry().unwrap().kind, FieldKind::Callout);
        assert_eq!(Text::make("Hello").content.as_deref(), Some("Hello"));
        assert_eq!(
            Tabs::make("Details").persist_tab_in_query_string().props["persistTab"],
            "tab"
        );
        assert!(FieldKind::Flex.is_layout());
    }

    #[test]
    fn masks_become_anchored_patterns() {
        assert_eq!(super::mask_pattern("99/aa"), "^[0-9][0-9]/[A-Za-z][A-Za-z]$");
        assert_eq!(super::mask_pattern("+20 (9)*"), "^\\+20 \\([0-9]\\)[A-Za-z0-9]$");
        let rule = laravel::validation::Rule::regex(super::mask_pattern("+9.9-9"));
        assert!(rule.is_ok());
    }

    use serde_json::{Map, Value, json};

    use super::*;

    #[test]
    fn rich_editor_html_keeps_only_formatting() {
        let cleaned = clean_html(
            r#"<h2 class="x" onclick="steal()">Title</h2><p>Hi <strong>there</strong><script>alert(1)</script></p><a href="javascript:alert(1)">bad</a><a href="https://example.com" target="_blank">good</a><img src=x onerror=alert(1)><h1>Big</h1>"#,
        );
        assert_eq!(
            cleaned,
            r#"<h2>Title</h2><p>Hi <strong>there</strong></p><a rel="noopener noreferrer nofollow">bad</a><a href="https://example.com" rel="noopener noreferrer nofollow">good</a>Big"#
        );
        let field = RichEditor::make("body");
        assert_eq!(field.clean(json!("<p>Hi</p>")), json!("<p>Hi</p>"));
        // Markup with no words in it is empty.
        assert_eq!(field.clean(json!("<p></p>")), Value::Null);
        assert_eq!(field.clean(json!("<p><br></p><p>&nbsp;</p>")), Value::Null);
        assert_eq!(field.clean(json!("<script>x</script>")), Value::Null);
    }

    #[test]
    fn builders_keep_their_own_fields_and_clean_inside_blocks() {
        let builder = Builder::make("content").blocks([
            Block::make("heading").schema([TextInput::make("text")]),
            Block::make("text").schema([RichEditor::make("body")]),
        ]);
        let cleaned = builder.clean(json!([
            { "type": "heading", "data": { "text": "Hello", "extra": 1 } },
            { "type": "unknown", "data": {} },
            { "type": "text", "data": { "body": "<p onclick=\"x\">Hi</p>" } },
            { "data": {} },
        ]));
        // Items of no known block stay as sent, for validation to refuse.
        assert_eq!(
            cleaned,
            json!([
                { "type": "heading", "data": { "text": "Hello" } },
                { "type": "unknown", "data": {} },
                { "type": "text", "data": { "body": "<p>Hi</p>" } },
                { "data": {} },
            ])
        );
        assert!(builder.is_json());
        assert_eq!(builder.empty_value(), json!([]));
    }

    fn data(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(map) => map,
            _ => unreachable!(),
        }
    }

    #[test]
    fn conditions_compare_values_as_forms_submit_them() {
        let published = Condition::new("status", vec![json!("published")], false, false);
        assert!(published.matches(&data(json!({ "status": "published" }))));
        assert!(!published.matches(&data(json!({ "status": "draft" }))));
        assert!(!published.matches(&data(json!({}))));

        let category = Condition::new("category_id", vec![json!(2)], false, false);
        assert!(category.matches(&data(json!({ "category_id": "2" }))));
        assert!(category.matches(&data(json!({ "category_id": 2.0 }))));

        let retail = Condition::new("channels", vec![json!("retail")], false, false);
        assert!(retail.matches(&data(json!({ "channels": ["web", "retail"] }))));
        assert!(!retail.matches(&data(json!({ "channels": ["web"] }))));

        let filled = Condition::new("company", Vec::new(), true, false);
        assert!(filled.matches(&data(json!({ "company": "Acme" }))));
        assert!(!filled.matches(&data(json!({ "company": "  " }))));
        assert!(!filled.matches(&data(json!({ "company": false }))));

        let not_archived = Condition::new("status", vec![json!("archived")], false, true);
        assert!(not_archived.matches(&data(json!({ "status": "draft" }))));
        assert!(!not_archived.matches(&data(json!({ "status": "archived" }))));
    }

    #[test]
    fn hidden_fields_and_layouts_are_left_out() {
        let form = Form::make().schema([
            Select::make("status").options([("draft", "Draft"), ("published", "Published")]),
            DatePicker::make("published_at")
                .required()
                .visible_when("status", "published"),
            Section::make("Discount")
                .visible_when_filled("discounted")
                .schema([TextInput::make("discount").required()]),
            Toggle::make("discounted"),
        ]);

        let draft =
            data(json!({ "status": "draft", "published_at": "2026-01-01", "discount": "5", "discounted": false }));
        let names: Vec<&str> = form.active(false, &draft).map(|field| field.name()).collect();
        assert_eq!(names, ["status", "discounted"]);

        let mut cleared = draft.clone();
        form.clear_hidden(false, &mut cleared);
        assert_eq!(
            Value::Object(cleared),
            json!({ "status": "draft", "discounted": false })
        );

        let published = data(json!({ "status": "published", "discounted": true }));
        let names: Vec<&str> = form.active(false, &published).map(|field| field.name()).collect();
        assert_eq!(names, ["status", "published_at", "discount", "discounted"]);
    }

    #[test]
    fn hidden_fields_inside_repeater_items_are_cleared() {
        let form = Form::make().schema([Repeater::make("variants").schema([
            Toggle::make("on_sale"),
            TextInput::make("sale_price").visible_when("on_sale", true),
        ])]);
        let mut input = data(json!({ "variants": [
            { "on_sale": true, "sale_price": "9" },
            { "on_sale": false, "sale_price": "9" },
        ] }));
        form.clear_hidden(false, &mut input);
        assert_eq!(
            input["variants"],
            json!([{ "on_sale": true, "sale_price": "9" }, { "on_sale": false }])
        );
    }

    #[test]
    fn custom_fields_carry_their_component_props_and_rules() {
        let field = CustomField::make("rating", "star-rating")
            .prop("max", 5)
            .required()
            .rule(Rule::min_value(1.0));
        let json = field.to_json(false, &std::collections::HashMap::new()).unwrap();
        assert_eq!(json["kind"], "custom");
        assert_eq!(json["component"], "star-rating");
        assert_eq!(json["props"], json!({ "max": 5 }));
        assert_eq!(field.rules("products", None).len(), 2);

        let entry = field.to_entry().unwrap();
        let json = entry.to_json(false, &std::collections::HashMap::new()).unwrap();
        assert_eq!(
            json["entry"]["format"],
            json!({ "type": "custom", "component": "star-rating" })
        );
        assert_eq!(json["entry"]["props"], json!({ "max": 5 }));

        let plain = TextInput::make("name")
            .to_json(false, &std::collections::HashMap::new())
            .unwrap();
        assert!(plain.get("component").is_none() && plain.get("props").is_none());
    }

    #[test]
    fn live_fields_in_repeater_items_reach_their_item_and_the_form() {
        let form = Form::make().schema([
            TextInput::make("prefix"),
            Repeater::make("variants").schema([
                TextInput::make("name").after_state_updated(|state| {
                    let prefix = state.text("../prefix").unwrap_or_default().to_owned();
                    let name = state.text("name").unwrap_or_default().to_owned();
                    state.set("sku", format!("{prefix}-{name}").to_uppercase());
                    state.set("../touched", true);
                }),
                TextInput::make("sku"),
            ]),
        ]);
        let data = json!({
            "prefix": "kb",
            "variants": [{ "name": "a", "sku": "" }, { "name": "red", "sku": "" }],
        });
        let data = data.as_object().unwrap();
        let changes = update_live(&form, false, data, "variants.1.name", Value::Null);
        assert_eq!(
            Value::Object(changes),
            json!({
                "variants": [{ "name": "a", "sku": "" }, { "name": "red", "sku": "KB-RED" }],
                "touched": true,
            })
        );
        // A path to nothing, or to a field without a hook, changes nothing.
        assert!(update_live(&form, false, data, "variants.9.name", Value::Null).is_empty());
        assert!(update_live(&form, false, data, "variants.0.sku", Value::Null).is_empty());
        assert!(update_live(&form, false, data, "prefix", Value::Null).is_empty());
    }

    #[test]
    fn live_fields_in_builder_blocks_reach_their_block() {
        let form = Form::make().schema([Builder::make("content").blocks([Block::make("heading").schema([
            TextInput::make("text").after_state_updated(|state| {
                let text = state.text("text").unwrap_or_default().to_owned();
                state.set("anchor", text.to_lowercase().replace(' ', "-"));
            }),
            TextInput::make("anchor"),
        ])])]);
        let data = json!({ "content": [{ "type": "heading", "data": { "text": "Our Story", "anchor": "" } }] });
        let changes = update_live(
            &form,
            true,
            data.as_object().unwrap(),
            "content.0.data.text",
            Value::Null,
        );
        assert_eq!(changes["content"][0]["data"]["anchor"], "our-story");
    }

    #[test]
    fn fields_are_found_by_their_path_through_repeaters_and_blocks() {
        let form = Form::make().schema([
            Section::make("Media").schema([FileUpload::make("image")]),
            Repeater::make("variants").schema([Grid::make(2).schema([FileUpload::make("photo")])]),
            Builder::make("content").blocks([Block::make("gallery").schema([FileUpload::make("image")])]),
        ]);
        assert_eq!(form.field_at(false, "image").unwrap().name(), "image");
        assert_eq!(form.field_at(false, "variants.photo").unwrap().name(), "photo");
        assert_eq!(form.field_at(false, "variants").unwrap().name(), "variants");
        assert_eq!(form.field_at(false, "content.gallery.image").unwrap().name(), "image");
        assert!(form.field_at(false, "content.heading.image").is_none());
        assert!(form.field_at(false, "image.photo").is_none());
        assert!(form.field_at(false, "photo").is_none());
    }

    #[test]
    fn only_revealable_passwords_say_so() {
        let plain = serde_json::to_value(TextInput::make("secret").password()).unwrap();
        assert!(plain.get("revealable").is_none());
        let revealable = serde_json::to_value(TextInput::make("secret").password().revealable()).unwrap();
        assert_eq!(revealable["revealable"], true);
        assert_eq!(revealable["kind"], "password");
    }
}
