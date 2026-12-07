//! Custom actions: buttons on a table's rows, its bulk selection, its header, and the view page,
//! each running a Rust closure, optionally after a confirmation or a small form in a modal.
//!
//! ```ignore
//! use polypanel::prelude::*;
//! use laravel::db::Values;
//!
//! Action::make("publish")
//!     .icon("check-circle")
//!     .color("success")
//!     .requires_confirmation()
//!     .visible(|record| record["status"] != "published")
//!     .action(|context| async move {
//!         context.query().update(Values::new().set("status", "published")).await?;
//!         Ok(())
//!     });
//! ```

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db::{Builder, col};
use serde_json::{Map, Value, json};

use crate::auth::Viewer;
use crate::forms::{Field, Form};
use crate::record;

type Handler = Arc<dyn Fn(ActionContext) -> Pin<Box<dyn Future<Output = laravel::Result<()>> + Send>> + Send + Sync>;
type Visibility = Arc<dyn Fn(&Map<String, Value>) -> bool + Send + Sync>;
type ReplicaHook = Arc<dyn Fn(&mut Map<String, Value>, &Map<String, Value>) + Send + Sync>;

/// What a [replicate action](Action::replicate) copies, and how it changes the copy.
#[derive(Clone, Default)]
pub(crate) struct Replica {
    /// Columns the copy leaves out, so they get their database defaults, and related fields it
    /// doesn't copy.
    pub(crate) excluded: Vec<String>,
    /// Changes the copy's columns, given the original's.
    pub(crate) mutate: Option<ReplicaHook>,
}

/// Where an action's button is shown, which decides what it acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionScope {
    /// On each table row and on the view page; acts on one record.
    Record,
    /// On the table's bulk bar; acts on the selected records.
    Bulk,
    /// On the list page's header; acts on no record in particular.
    Header,
}

/// What an action's closure receives.
pub struct ActionContext {
    table: String,
    primary_key: String,
    record: Option<Map<String, Value>>,
    ids: Vec<Value>,
    data: Map<String, Value>,
    viewer: Viewer,
}

impl ActionContext {
    /// The user who ran the action.
    pub fn viewer(&self) -> &Viewer {
        &self.viewer
    }

    /// The record a row or view page action runs on.
    pub fn record(&self) -> Option<&Map<String, Value>> {
        self.record.as_ref()
    }

    /// The keys of the records the action runs on: one for a record action, the selection for a
    /// bulk action, and none for a header action.
    pub fn ids(&self) -> &[Value] {
        &self.ids
    }

    /// The validated values of the action's modal form.
    pub fn data(&self) -> &Map<String, Value> {
        &self.data
    }

    /// One value of the action's modal form.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.data.get(name)
    }

    /// A query on the resource's table, limited to [`ids`](Self::ids).
    pub fn query(&self) -> Builder {
        let keys = self.ids.iter().filter_map(record::key_value).collect::<Vec<_>>();
        record::table(&self.table).filter(col(self.primary_key.as_str()).is_in(keys))
    }

    /// A query on the whole resource table.
    pub fn table(&self) -> Builder {
        record::table(&self.table)
    }
}

/// A custom action. Add record actions with [`Table::actions`](crate::tables::Table::actions), bulk
/// actions with [`Table::bulk_actions`](crate::tables::Table::bulk_actions), and header actions
/// with [`Table::header_actions`](crate::tables::Table::header_actions).
#[derive(Clone)]
pub struct Action {
    pub(crate) name: String,
    label: Option<String>,
    icon: Option<String>,
    color: String,
    requires_confirmation: bool,
    modal_heading: Option<String>,
    modal_description: Option<String>,
    modal_submit_label: Option<String>,
    success_message: Option<String>,
    deselect: bool,
    pub(crate) form: Vec<Field>,
    handler: Option<Handler>,
    visible: Option<Visibility>,
    key_bindings: Vec<String>,
    pub(crate) replica: Option<Replica>,
    style: Option<&'static str>,
    slide_over: bool,
    modal_width: Option<&'static str>,
    select: bool,
    pub(crate) group: Option<Arc<GroupSpec>>,
}

/// How an [`ActionGroup`]'s menu button looks; shared by the actions in it.
#[derive(Debug)]
pub(crate) struct GroupSpec {
    pub(crate) id: usize,
    label: Option<String>,
    icon: String,
    color: String,
    button: bool,
}

/// Actions behind one menu button, to keep a row or a header short:
///
/// ```ignore
/// Table::make().action_group(
///     ActionGroup::make([Action::make("publish"), Action::make("archive")])
///         .label("Status")
///         .icon("adjustments-horizontal"),
/// )
/// ```
///
/// A row's group shows as an icon button, with its label as the tooltip; a header's or a bulk
/// bar's shows as a button with its label. Add a group with
/// [`Table::action_group`](crate::tables::Table::action_group),
/// [`Table::bulk_action_group`](crate::tables::Table::bulk_action_group), or
/// [`Table::header_action_group`](crate::tables::Table::header_action_group).
#[derive(Clone, Debug)]
pub struct ActionGroup {
    actions: Vec<Action>,
    label: Option<String>,
    icon: Option<String>,
    color: String,
    button: bool,
}

impl ActionGroup {
    pub fn make(actions: impl IntoIterator<Item = Action>) -> Self {
        Self {
            actions: actions.into_iter().collect(),
            label: None,
            icon: None,
            color: "gray".to_owned(),
            button: false,
        }
    }

    /// The menu button's label: its text in a header or bulk bar, its tooltip in a row. Defaults
    /// to "More actions".
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The menu button's Heroicons name. Defaults to `ellipsis-vertical`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The menu button's color. Defaults to `gray`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = color.into();
        self
    }

    /// Show a row's menu button with its label, like a header's, instead of an icon alone.
    #[must_use]
    pub fn button(mut self) -> Self {
        self.button = true;
        self
    }

    /// The group's actions, each knowing its group; `id` tells groups in one list apart.
    pub(crate) fn into_actions(self, id: usize) -> Vec<Action> {
        let spec = Arc::new(GroupSpec {
            id,
            label: self.label,
            icon: self.icon.unwrap_or_else(|| "ellipsis-vertical".to_owned()),
            color: self.color,
            button: self.button,
        });
        self.actions
            .into_iter()
            .map(|mut action| {
                action.group = Some(spec.clone());
                action
            })
            .collect()
    }
}

/// The widths [`Action::modal_width`] takes.
const MODAL_WIDTHS: &[&str] = &[
    "sm", "md", "lg", "xl", "2xl", "3xl", "4xl", "5xl", "6xl", "7xl", "screen",
];

impl fmt::Debug for Action {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Action")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Action {
    /// An action named `name`, which is part of its URL and must be unique within the resource.
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: None,
            icon: None,
            color: "primary".to_owned(),
            requires_confirmation: false,
            modal_heading: None,
            modal_description: None,
            modal_submit_label: None,
            success_message: None,
            deselect: true,
            form: Vec::new(),
            handler: None,
            visible: None,
            key_bindings: Vec::new(),
            replica: None,
            style: None,
            slide_over: false,
            modal_width: None,
            select: false,
            group: None,
        }
    }

    /// A header action shown as a select: choosing an option runs the action, whose closure reads
    /// the option's value with `context.get("value")`. Only the given values are accepted.
    ///
    /// ```ignore
    /// Action::select("status_view", [("all", "All statuses"), ("draft", "Drafts")])
    ///     .action(|context| async move { /* context.get("value") */ Ok(()) })
    /// ```
    pub fn select<V, L>(name: impl Into<String>, options: impl IntoIterator<Item = (V, L)>) -> Self
    where
        V: Into<String>,
        L: Into<String>,
    {
        let mut action = Self::make(name);
        action.select = true;
        let select = crate::forms::Select::make("value").required().options(options);
        action.form = vec![select];
        action
    }

    /// A record action that copies the record into a new one and opens the copy's edit form.
    ///
    /// The copy takes every column except the primary key and those named in
    /// [`excluding`](Self::excluding), fresh timestamps, its own copies of uploaded files, and the
    /// original's many-to-many choices and has one record. Values filled in the action's
    /// [`form`](Self::form) replace the copied ones, which suits unique columns:
    ///
    /// ```ignore
    /// Action::replicate()
    ///     .excluding(["published_at"])
    ///     .form([TextInput::make("sku").required().unique()])
    ///     .mutate_replica(|replica, _original| {
    ///         replica.insert("status".into(), "draft".into());
    ///     })
    /// ```
    ///
    /// The resource's create hooks don't run. Add it with
    /// [`Table::actions`](crate::tables::Table::actions); it shows to users who may create records.
    pub fn replicate() -> Self {
        Self::make("replicate")
            .icon("square-2-stack")
            .color("gray")
            .requires_confirmation()
            .modal_description("A copy of this record will be created.")
            .modal_submit_label("Replicate")
            .success_notification("Replicated.")
            .with_replica()
    }

    fn with_replica(mut self) -> Self {
        self.replica = Some(Replica::default());
        self
    }

    /// Columns a [replicate action](Self::replicate) leaves out of the copy, and fields of its has
    /// one layouts and many-to-many selects, such as a unique column of a has one record.
    #[must_use]
    pub fn excluding<I, S>(mut self, columns: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        if let Some(replica) = &mut self.replica {
            replica.excluded = columns.into_iter().map(Into::into).collect();
        }
        self
    }

    /// Change a [replicate action](Self::replicate)'s copy before it is saved. The closure gets the
    /// copy's columns, with the form's values in them, and the original's columns as stored.
    #[must_use]
    pub fn mutate_replica(
        mut self,
        mutate: impl Fn(&mut Map<String, Value>, &Map<String, Value>) + Send + Sync + 'static,
    ) -> Self {
        if let Some(replica) = &mut self.replica {
            replica.mutate = Some(Arc::new(mutate));
        }
        self
    }

    /// Keyboard shortcuts that run the action, such as `mod+shift+p`. `mod` is Ctrl, or ⌘ on a
    /// Mac; `ctrl`, `meta`, `alt`, and `shift` combine with one key. Header actions and the view
    /// page's actions listen for them; a shortcut without a modifier doesn't fire while the user
    /// is typing.
    #[must_use]
    pub fn key_bindings<I, S>(mut self, bindings: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.key_bindings = bindings
            .into_iter()
            .map(|binding| binding.into().to_lowercase())
            .collect();
        self
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// A Heroicons outline name, such as `check-circle`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// `primary`, `success`, `warning`, `danger`, `info`, or `gray`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = color.into();
        self
    }

    /// Ask "Are you sure?" in a modal before running.
    #[must_use]
    pub fn requires_confirmation(mut self) -> Self {
        self.requires_confirmation = true;
        self
    }

    #[must_use]
    pub fn modal_heading(mut self, heading: impl Into<String>) -> Self {
        self.modal_heading = Some(heading.into());
        self
    }

    #[must_use]
    pub fn modal_description(mut self, description: impl Into<String>) -> Self {
        self.modal_description = Some(description.into());
        self
    }

    #[must_use]
    pub fn modal_submit_label(mut self, label: impl Into<String>) -> Self {
        self.modal_submit_label = Some(label.into());
        self
    }

    /// Fields to fill in a modal before running; their values are validated, then handed to the
    /// closure as [`ActionContext::data`].
    #[must_use]
    pub fn form(mut self, fields: impl IntoIterator<Item = impl Into<Field>>) -> Self {
        self.form = fields.into_iter().map(Into::into).collect();
        self
    }

    /// The toast shown after the action ran. Defaults to "Done.".
    #[must_use]
    pub fn success_notification(mut self, message: impl Into<String>) -> Self {
        self.success_message = Some(message.into());
        self
    }

    /// Keep a bulk action's selection after it ran.
    #[must_use]
    pub fn keep_selection(mut self) -> Self {
        self.deselect = false;
        self
    }

    /// Show a record action only on records for which `visible` returns `true`. The record holds
    /// the table's columns on the list page, and every column on the view page.
    #[must_use]
    pub fn visible(mut self, visible: impl Fn(&Map<String, Value>) -> bool + Send + Sync + 'static) -> Self {
        self.visible = Some(Arc::new(visible));
        self
    }

    /// Show the action as a solid button. Header and view page actions are buttons already; a
    /// record action with a style shows in its row instead of the row's "more" menu.
    #[must_use]
    pub fn button(mut self) -> Self {
        self.style = Some("button");
        self
    }

    /// Show the action as a link: a colored label with its icon.
    #[must_use]
    pub fn link(mut self) -> Self {
        self.style = Some("link");
        self
    }

    /// Show the action as its icon alone, with the label as the tooltip and for screen readers.
    #[must_use]
    pub fn icon_button(mut self) -> Self {
        self.style = Some("icon");
        self
    }

    /// Open the action's confirmation or form in a panel that slides in from the side, instead of a
    /// modal in the middle of the screen.
    #[must_use]
    pub fn slide_over(mut self) -> Self {
        self.slide_over = true;
        self
    }

    /// The modal's or slide-over's width: `sm`, `md`, `lg` (the default), `xl`, `2xl` up to `7xl`,
    /// or `screen`.
    ///
    /// # Panics
    ///
    /// When `width` is none of those.
    #[must_use]
    pub fn modal_width(mut self, width: &str) -> Self {
        let width = MODAL_WIDTHS
            .iter()
            .find(|known| **known == width)
            .unwrap_or_else(|| panic!("modal width {width:?} is not one of {MODAL_WIDTHS:?}"));
        self.modal_width = Some(width);
        self
    }

    /// What the action does.
    #[must_use]
    pub fn action<F, Fut>(mut self, handler: F) -> Self
    where
        F: Fn(ActionContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<()>> + Send + 'static,
    {
        self.handler = Some(Arc::new(move |context| Box::pin(handler(context))));
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn is_visible_for(&self, record: &Map<String, Value>) -> bool {
        self.visible.as_ref().is_none_or(|visible| visible(record))
    }

    pub(crate) fn has_visibility(&self) -> bool {
        self.visible.is_some()
    }

    pub(crate) fn success_message(&self) -> String {
        self.success_message.clone().unwrap_or_else(|| "Done.".to_owned())
    }

    pub(crate) fn form_schema(&self) -> Form {
        Form::make().columns(1).schema(self.form.iter().cloned())
    }

    pub(crate) async fn to_json(&self) -> laravel::Result<Value> {
        let label = self.label.clone().unwrap_or_else(|| crate::headline(&self.name));
        let mut form = if self.form.is_empty() {
            Value::Null
        } else {
            self.form_schema().to_json_preloaded().await?
        };
        if self.select {
            // In a menu, a select action asks for its option in a modal, under its own label.
            form["fields"][0]["label"] = json!(label);
        }
        Ok(json!({
            "name": self.name,
            "label": label,
            "icon": self.icon,
            "color": self.color,
            "requiresConfirmation": self.requires_confirmation,
            "modalHeading": self.modal_heading.clone().unwrap_or_else(|| label.clone()),
            "modalDescription": self.modal_description,
            "modalSubmitLabel": self.modal_submit_label.clone().unwrap_or_else(|| "Confirm".to_owned()),
            "deselect": self.deselect,
            "keyBindings": self.key_bindings,
            "replicate": self.replica.is_some(),
            "style": self.style,
            "slideOver": self.slide_over,
            "modalWidth": self.modal_width,
            "select": self.select,
            "group": self.group.as_ref().map(|group| json!({
                "id": group.id,
                "label": group.label.clone().unwrap_or_else(|| "More actions".to_owned()),
                "icon": group.icon,
                "color": group.color,
                "button": group.button,
            })),
            "form": form,
        }))
    }

    pub(crate) async fn run(
        &self,
        table: &str,
        primary_key: &str,
        record: Option<Map<String, Value>>,
        ids: Vec<Value>,
        data: Map<String, Value>,
        viewer: Viewer,
    ) -> laravel::Result<()> {
        let Some(handler) = &self.handler else {
            return Ok(());
        };
        handler(ActionContext {
            table: table.to_owned(),
            primary_key: primary_key.to_owned(),
            record,
            ids,
            data,
            viewer,
        })
        .await
    }
}

/// Serialize a list of actions for the frontend.
pub(crate) async fn to_json(actions: &[Action]) -> laravel::Result<Vec<Value>> {
    let mut list = Vec::with_capacity(actions.len());
    for action in actions {
        list.push(action.to_json().await?);
    }
    Ok(list)
}

/// The names of the record actions hidden on `record` by their visibility rule.
pub(crate) fn hidden_for(actions: &[Action], record: &Map<String, Value>) -> Vec<String> {
    actions
        .iter()
        .filter(|action| action.has_visibility() && !action.is_visible_for(record))
        .map(|action| action.name.clone())
        .collect()
}
