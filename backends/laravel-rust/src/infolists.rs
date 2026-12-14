//! Infolists: the read-only entries of a resource's view page.
//!
//! An entry is a [`Field`] of kind [`FieldKind::Entry`], so it lays out inside the same
//! [`Section`](crate::forms::Section), [`Grid`](crate::forms::Grid), and
//! [`Tabs`](crate::forms::Tabs) components as a form.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::forms::{Field, FieldKind, Form};

/// How the React view page formats an entry's value.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EntryFormat {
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
    Color,
    Markdown,
    /// HTML from a rich editor, shown formatted.
    Html,
    /// A builder's JSON list of blocks, each shown with its kind's entries.
    Blocks,
    /// A JSON list, shown as badges.
    List,
    /// A JSON object, shown as a table of keys and values.
    KeyValue,
    /// A JSON list of objects, each shown with the entry's child entries.
    Repeatable,
    /// Uploaded images, shown from the paths the value holds.
    Image {
        #[serde(skip)]
        disk: String,
        circular: bool,
        /// The height in pixels.
        size: u32,
    },
    /// Uploaded files, shown as download links.
    Files {
        #[serde(skip)]
        disk: String,
    },
    /// Code in a monospace block, such as JSON, which is shown indented.
    Code {
        #[serde(skip_serializing_if = "Option::is_none")]
        language: Option<String>,
    },
    /// Drawn by a React component registered under `component` with `registerEntry`.
    Custom {
        component: String,
    },
}

impl EntryFormat {
    pub(crate) fn is_json(&self) -> bool {
        matches!(
            self,
            Self::List | Self::KeyValue | Self::Repeatable | Self::Blocks | Self::Image { .. } | Self::Files { .. }
        )
    }

    /// The storage disk of an image or files entry.
    pub(crate) fn disk(&self) -> Option<&str> {
        match self {
            Self::Image { disk, .. } | Self::Files { disk } => Some(disk),
            _ => None,
        }
    }

    pub(crate) fn is_boolean(&self) -> bool {
        matches!(self, Self::Boolean)
    }
}

/// What a [`Field`] of kind [`FieldKind::Entry`] carries besides its label and layout.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntrySpec {
    pub(crate) format: EntryFormat,
    #[serde(skip_serializing_if = "Option::is_none")]
    placeholder: Option<String>,
    copyable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<usize>,
    /// Settings for a custom entry's component.
    #[serde(skip_serializing_if = "Map::is_empty")]
    props: Map<String, Value>,
}

impl EntrySpec {
    pub(crate) fn new(format: EntryFormat) -> Self {
        Self {
            format,
            placeholder: None,
            copyable: false,
            limit: None,
            props: Map::new(),
        }
    }

    pub(crate) fn with_props(mut self, props: Map<String, Value>) -> Self {
        self.props = props;
        self
    }
}

/// An infolist entry. Build one with [`TextEntry`], [`IconEntry`], [`ColorEntry`],
/// [`KeyValueEntry`], or [`RepeatableEntry`].
///
/// Read a related record's column through a [`BelongsTo`](crate::relationships::BelongsTo)
/// relationship with a dotted name, as `TextEntry::make("category.name")`.
#[derive(Clone, Debug)]
pub struct Entry {
    name: String,
    label: Option<String>,
    helper_text: Option<String>,
    column_span: Option<u8>,
    prefix: Option<String>,
    suffix: Option<String>,
    options: Vec<(String, String)>,
    relationship: Option<(String, String)>,
    spec: EntrySpec,
    children: Vec<Entry>,
}

impl Entry {
    fn new(name: impl Into<String>, format: EntryFormat) -> Self {
        Self {
            name: name.into(),
            label: None,
            helper_text: None,
            column_span: None,
            prefix: None,
            suffix: None,
            options: Vec::new(),
            relationship: None,
            spec: EntrySpec::new(format),
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn helper_text(mut self, text: impl Into<String>) -> Self {
        self.helper_text = Some(text.into());
        self
    }

    #[must_use]
    pub fn column_span(mut self, span: u8) -> Self {
        self.column_span = Some(span);
        self
    }

    #[must_use]
    pub fn column_span_full(self) -> Self {
        self.column_span(u8::MAX)
    }

    /// The text shown when the value is empty, instead of a dash.
    #[must_use]
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.spec.placeholder = Some(text.into());
        self
    }

    /// Show a button that copies the value to the clipboard.
    #[must_use]
    pub fn copyable(mut self) -> Self {
        self.spec.copyable = true;
        self
    }

    /// Shorten long text to `characters`, with an ellipsis.
    #[must_use]
    pub fn limit(mut self, characters: usize) -> Self {
        self.spec.limit = Some(characters);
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

    /// Show the `title` column of another table's rows instead of the keys the value holds, as
    /// for a many-to-many select: `TextEntry::make("collections").list().relationship("collections", "name")`.
    #[must_use]
    pub fn relationship(mut self, table: impl Into<String>, title: impl Into<String>) -> Self {
        self.relationship = Some((table.into(), title.into()));
        self
    }

    /// Show labels instead of stored values, as for a select field.
    #[must_use]
    pub fn options<V: Into<String>, L: Into<String>>(mut self, options: impl IntoIterator<Item = (V, L)>) -> Self {
        self.options = options
            .into_iter()
            .map(|(value, label)| (value.into(), label.into()))
            .collect();
        self
    }

    #[must_use]
    pub fn badge(mut self) -> Self {
        self.spec.format = EntryFormat::Badge { colors: Vec::new() };
        self
    }

    /// Color badges by value, as in `.colors([("draft", "gray"), ("published", "success")])`.
    #[must_use]
    pub fn colors<V: Into<String>, C: Into<String>>(mut self, colors: impl IntoIterator<Item = (V, C)>) -> Self {
        self.spec.format = EntryFormat::Badge {
            colors: colors
                .into_iter()
                .map(|(value, color)| (value.into(), color.into()))
                .collect(),
        };
        self
    }

    #[must_use]
    pub fn date(mut self) -> Self {
        self.spec.format = EntryFormat::Date;
        self
    }

    #[must_use]
    pub fn date_time(mut self) -> Self {
        self.spec.format = EntryFormat::DateTime;
        self
    }

    #[must_use]
    pub fn money(mut self, currency: impl Into<String>) -> Self {
        self.spec.format = EntryFormat::Money {
            currency: currency.into(),
        };
        self
    }

    #[must_use]
    pub fn numeric(mut self, decimals: u8) -> Self {
        self.spec.format = EntryFormat::Number { decimals };
        self
    }

    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.spec.format = EntryFormat::Boolean;
        self
    }

    /// Render the value as Markdown.
    #[must_use]
    pub fn markdown(mut self) -> Self {
        self.spec.format = EntryFormat::Markdown;
        self
    }

    /// Render the value as rich text, such as a [`RichEditor`](crate::forms::RichEditor)'s; the
    /// browser keeps only formatting, as the editor does.
    #[must_use]
    pub fn html(mut self) -> Self {
        self.spec.format = EntryFormat::Html;
        self
    }

    /// Show a JSON list as badges.
    #[must_use]
    pub fn list(mut self) -> Self {
        self.spec.format = EntryFormat::List;
        self
    }

    /// The storage disk an [`ImageEntry`] or [`FileEntry`] reads from: `public` by default.
    #[must_use]
    pub fn disk(mut self, name: impl Into<String>) -> Self {
        if let EntryFormat::Image { disk, .. } | EntryFormat::Files { disk } = &mut self.spec.format {
            *disk = name.into();
        }
        self
    }

    /// Show an [`ImageEntry`] as a circle, as for avatars.
    #[must_use]
    pub fn circular(mut self) -> Self {
        if let EntryFormat::Image { circular, .. } = &mut self.spec.format {
            *circular = true;
        }
        self
    }

    /// The height of an [`ImageEntry`], in pixels.
    #[must_use]
    pub fn size(mut self, pixels: u32) -> Self {
        if let EntryFormat::Image { size, .. } = &mut self.spec.format {
            *size = pixels;
        }
        self
    }

    /// Pass a setting to a [`CustomEntry`]'s component, as `.prop("max", 5)`.
    #[must_use]
    pub fn prop(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.spec.props.insert(key.into(), value.into());
        self
    }

    /// A [`CodeEntry`]'s language, such as `json` or `html`, named for screen readers and used to
    /// indent JSON.
    #[must_use]
    pub fn language(mut self, language: impl Into<String>) -> Self {
        if let EntryFormat::Code { language: current } = &mut self.spec.format {
            *current = Some(language.into());
        }
        self
    }

    /// The entries shown for each item of a [`RepeatableEntry`].
    #[must_use]
    pub fn schema(mut self, entries: impl IntoIterator<Item = Entry>) -> Self {
        self.children = entries.into_iter().collect();
        self
    }
}

impl From<Entry> for Field {
    fn from(entry: Entry) -> Self {
        let mut field = Field::entry(entry.name, entry.spec);
        if let Some(label) = entry.label {
            field = field.label(label);
        }
        if let Some(text) = entry.helper_text {
            field = field.helper_text(text);
        }
        if let Some(span) = entry.column_span {
            field = field.column_span(span);
        }
        if let Some(prefix) = entry.prefix {
            field = field.prefix(prefix);
        }
        if let Some(suffix) = entry.suffix {
            field = field.suffix(suffix);
        }
        if !entry.options.is_empty() {
            field = field.options(entry.options);
        }
        if let Some((table, title)) = entry.relationship {
            field = field.relationship(table, title);
        }
        field.schema(entry.children)
    }
}

/// Shows uploaded images from the path, or list of paths, the column holds.
pub struct ImageEntry;

impl ImageEntry {
    pub fn make(name: impl Into<String>) -> Entry {
        Entry::new(
            name,
            EntryFormat::Image {
                disk: "public".to_owned(),
                circular: false,
                size: 96,
            },
        )
    }
}

/// Shows uploaded files as download links.
pub struct FileEntry;

impl FileEntry {
    pub fn make(name: impl Into<String>) -> Entry {
        Entry::new(
            name,
            EntryFormat::Files {
                disk: "public".to_owned(),
            },
        )
    }
}

/// Shows a value with your own React component, registered in the browser under `component`
/// with `registerEntry` (or a plugin's `entries`): `CustomEntry::make("rating", "star-rating")`.
pub struct CustomEntry;

impl CustomEntry {
    pub fn make(name: impl Into<String>, component: impl Into<String>) -> Entry {
        Entry::new(
            name,
            EntryFormat::Custom {
                component: component.into(),
            },
        )
    }
}

/// Shows a value as text, or with [`badge`](Entry::badge), [`date`](Entry::date),
/// [`money`](Entry::money), [`markdown`](Entry::markdown), [`list`](Entry::list), and other formats.
pub struct TextEntry;

impl TextEntry {
    pub fn make(name: impl Into<String>) -> Entry {
        Entry::new(name, EntryFormat::Text)
    }
}

/// Shows a boolean as a check or a cross.
pub struct IconEntry;

impl IconEntry {
    pub fn make(name: impl Into<String>) -> Entry {
        Entry::new(name, EntryFormat::Boolean)
    }
}

/// Shows a color swatch next to its hex value.
pub struct ColorEntry;

impl ColorEntry {
    pub fn make(name: impl Into<String>) -> Entry {
        Entry::new(name, EntryFormat::Color)
    }
}

/// Shows code, or a JSON value indented, in a monospace block with a copy button:
/// `CodeEntry::make("settings").language("json")`.
pub struct CodeEntry;

impl CodeEntry {
    pub fn make(name: impl Into<String>) -> Entry {
        Entry::new(name, EntryFormat::Code { language: None })
    }
}

/// A relation manager's table inside the infolist, such as in a tab, in place of under the page:
/// `RelationTable::make("addresses")`, named by the manager's relationship.
pub struct RelationTable;

impl RelationTable {
    pub fn make(relationship: impl Into<String>) -> Field {
        let relationship = relationship.into();
        Field::new_decoration(FieldKind::RelationTable, relationship).column_span_full()
    }
}

/// Shows a JSON object as a table of keys and values.
pub struct KeyValueEntry;

impl KeyValueEntry {
    pub fn make(name: impl Into<String>) -> Entry {
        Entry::new(name, EntryFormat::KeyValue)
    }
}

/// Shows each item of a JSON list of objects with the entries given to [`schema`](Entry::schema).
pub struct RepeatableEntry;

impl RepeatableEntry {
    pub fn make(name: impl Into<String>) -> Entry {
        Entry::new(name, EntryFormat::Repeatable)
    }
}

/// The entries of a resource's view page, laid out like a [`Form`].
#[derive(Clone, Debug, Default)]
pub struct Infolist {
    columns: u8,
    components: Vec<Field>,
}

impl Infolist {
    pub fn make() -> Self {
        Self {
            columns: 2,
            components: Vec::new(),
        }
    }

    /// The entries and layout components, as `[TextEntry::make("name").into(), Section::make(..)]`
    /// or, when every item is an entry, `[TextEntry::make("name"), TextEntry::make("sku")]`.
    #[must_use]
    pub fn schema(mut self, components: impl IntoIterator<Item = impl Into<Field>>) -> Self {
        self.components = components.into_iter().map(Into::into).collect();
        self
    }

    #[must_use]
    pub fn columns(mut self, columns: u8) -> Self {
        self.columns = columns.clamp(1, 4);
        self
    }

    pub fn components(&self) -> &[Field] {
        &self.components
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// An infolist that mirrors a form: each field becomes an entry formatted for its kind, and
    /// layouts are kept. Passwords, hidden fields, and placeholders are left out.
    pub fn from_form(form: &Form) -> Self {
        Self {
            columns: form.column_count(),
            components: form.components().iter().filter_map(Field::to_entry).collect(),
        }
    }

    /// Every entry, outside of layout components.
    pub(crate) fn entries(&self) -> Vec<&Field> {
        let mut entries = Vec::new();
        for component in &self.components {
            component.collect_leaves(false, None, &mut entries);
        }
        entries
    }

    pub(crate) async fn to_json(&self) -> laravel::Result<Value> {
        let mut options = HashMap::new();
        for entry in self.entries() {
            if let Some(source) = &entry.relationship {
                options.insert(entry.name.clone(), source.load().await?);
            }
        }
        let components: Vec<Value> = self
            .components
            .iter()
            .filter_map(|component| component.to_json(false, &options))
            .collect();
        Ok(json!({ "columns": self.columns, "fields": components }))
    }
}

/// The relationship names that dotted entries, such as `category.name`, read through.
pub(crate) fn relation_names(entries: &[&Field]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        if entry.kind == FieldKind::Entry
            && let Some((relation, _)) = entry.name.split_once('.')
            && !names.iter().any(|name| name == relation)
        {
            names.push(relation.to_owned());
        }
    }
    names
}
