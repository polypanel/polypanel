//! Custom actions: buttons on a table's rows, its bulk selection, its header, and the view page,
//! each running a Rust closure, optionally after a confirmation or a small form in a modal.
//!
//! ```ignore
//! use tram::prelude::*;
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
}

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
        }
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
            "form": if self.form.is_empty() { Value::Null } else { self.form_schema().to_json_preloaded().await? },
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
