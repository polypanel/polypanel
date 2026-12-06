use std::sync::Arc;

use polypanel::prelude::*;

use crate::models::User;

pub struct CustomerResource;

pub(crate) const COUNTRIES: [(&str, &str); 5] = [
    ("EG", "Egypt"),
    ("SA", "Saudi Arabia"),
    ("AE", "United Arab Emirates"),
    ("US", "United States"),
    ("DE", "Germany"),
];

impl Resource for CustomerResource {
    fn model_table(&self) -> &str {
        "customers"
    }

    fn navigation_icon(&self) -> &str {
        "users"
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("name")
    }

    fn globally_searchable_attributes(&self) -> Vec<&str> {
        vec!["name", "email"]
    }

    fn global_search_details(&self) -> Vec<(&str, &str)> {
        vec![("Email", "email")]
    }

    fn soft_deletes(&self) -> bool {
        true
    }

    fn relation_managers(&self) -> Vec<Arc<dyn RelationManager>> {
        vec![Arc::new(AddressesRelationManager), Arc::new(NotesRelationManager)]
    }

    /// Addresses and notes under one tab on the customer's pages.
    fn relation_groups(&self) -> Vec<RelationGroup> {
        vec![RelationGroup::make("Contact book", ["addresses", "notes"]).icon("users")]
    }

    /// Beside a customer's pages: its view and edit pages, its notes on a page of their own, and
    /// its addresses, a nested resource.
    fn record_sub_navigation(&self) -> Vec<RecordPage> {
        vec![
            RecordPage::view(),
            RecordPage::edit(),
            RecordPage::related("notes").icon("chat-bubble-left-right"),
            RecordPage::nested("addresses"),
        ]
    }

    /// Staff hear about each new customer under the bell, through the database channel.
    fn after_create<'a>(
        &'a self,
        record: &'a serde_json::Map<String, serde_json::Value>,
        _viewer: &'a Viewer,
    ) -> HookFuture<'a> {
        Box::pin(async move {
            let staff = User::query()
                .filter(User::email.ends_with("@example.com"))
                .get()
                .await?;
            let notification = crate::notifications::NewCustomer {
                name: record
                    .get("name")
                    .and_then(|name| name.as_str())
                    .unwrap_or_default()
                    .to_owned(),
                url: format!("/admin/customers/{}", record.get("id").cloned().unwrap_or_default()),
            };
            laravel::notification::to(&staff).send(notification).await?;
            Ok(())
        })
    }

    /// Only staff, with an `@example.com` address, open a customer's record, and so its addresses.
    fn can_view(&self, viewer: &Viewer, _record: &serde_json::Map<String, serde_json::Value>) -> bool {
        viewer
            .user::<User>()
            .is_some_and(|user| user.email.ends_with("@example.com"))
    }

    /// Active customers have to be deactivated before they can be deleted.
    fn can_delete(&self, _viewer: &Viewer, record: &serde_json::Map<String, serde_json::Value>) -> bool {
        record.get("is_active").and_then(serde_json::Value::as_bool) != Some(true)
    }

    fn form(&self, form: Form) -> Form {
        form.columns(1).schema([Wizard::make().steps([
            Step::make("Profile")
                .description("Who the customer is")
                .icon("user-circle")
                .columns(2)
                .schema([
                    TextInput::make("name").required().max_length(255),
                    TextInput::make("email")
                        .email()
                        .required()
                        .unique()
                        .prefix_icon("envelope")
                        .autocomplete("email"),
                    // Typed as +20 100 123 4567, whatever the user types between the digits.
                    TextInput::make("phone")
                        .max_length(32)
                        .mask("+99 999 999 9999")
                        .autocomplete("tel")
                        .hint("Optional"),
                ]),
            Step::make("Address")
                .description("Where they live")
                .icon("globe-alt")
                .columns(2)
                .schema([
                    Select::make("country").options(COUNTRIES).searchable(),
                    Select::make("city")
                        .depends_on("country")
                        .options_when(
                            "EG",
                            [("cairo", "Cairo"), ("alexandria", "Alexandria"), ("giza", "Giza")],
                        )
                        .options_when("SA", [("riyadh", "Riyadh"), ("jeddah", "Jeddah")])
                        .options_when("AE", [("dubai", "Dubai"), ("abu-dhabi", "Abu Dhabi")])
                        .options_when("US", [("new-york", "New York"), ("san-francisco", "San Francisco")])
                        .options_when("DE", [("berlin", "Berlin"), ("munich", "Munich")]),
                    Toggle::make("is_active").label("Active").default(true),
                ]),
        ])])
    }

    fn table(&self, table: Table) -> Table {
        table
            // A real table would queue at a thousand rows or more; five shows it with the seeded
            // customers. Smaller exports, such as a few selected rows, still download right away.
            .queue_exports_over(5)
            .columns([
                TextColumn::make("name").searchable().sortable().description("email"),
                TextColumn::make("phone").searchable(),
                TextColumn::make("country").badge().sortable(),
                IconColumn::make("is_active").label("Active").boolean(),
                TextColumn::make("created_at").label("Joined").date().sortable(),
            ])
            .filters([
                SelectFilter::make("country").options(COUNTRIES),
                TernaryFilter::make("is_active").label("Active"),
            ])
            .default_sort("created_at", true)
    }
}

/// The customer's addresses, in the "Contact book" tab.
pub struct AddressesRelationManager;

impl RelationManager for AddressesRelationManager {
    fn relationship(&self) -> &str {
        "addresses"
    }

    fn related_table(&self) -> &str {
        "addresses"
    }

    fn foreign_key(&self) -> &str {
        "customer_id"
    }

    fn record_title_attribute(&self) -> &str {
        "label"
    }

    fn form(&self, form: Form) -> Form {
        super::addresses::AddressResource.form(form)
    }

    fn table(&self, table: Table) -> Table {
        table.columns([
            TextColumn::make("label").label("Name"),
            TextColumn::make("line").label("Street"),
            TextColumn::make("city"),
        ])
    }
}

/// Staff notes on the customer: in the "Contact book" tab, and on a page of their own.
pub struct NotesRelationManager;

impl RelationManager for NotesRelationManager {
    fn relationship(&self) -> &str {
        "notes"
    }

    fn related_table(&self) -> &str {
        "customer_notes"
    }

    fn foreign_key(&self) -> &str {
        "customer_id"
    }

    fn record_title_attribute(&self) -> &str {
        "body"
    }

    fn form(&self, form: Form) -> Form {
        form.schema([Textarea::make("body").label("Note").required().max_length(1000)])
    }

    fn table(&self, table: Table) -> Table {
        table.columns([
            TextColumn::make("body").label("Note").searchable(),
            TextColumn::make("created_at").label("Written").date_time().sortable(),
        ])
    }
}
