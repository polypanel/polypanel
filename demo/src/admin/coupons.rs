use serde_json::{Map, Value};
use tram::prelude::*;

use crate::models::User;

/// Discount codes: a small table managed from its list page alone, in modals.
pub struct CouponResource;

impl Resource for CouponResource {
    fn model_table(&self) -> &str {
        "coupons"
    }

    fn simple(&self) -> bool {
        true
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("code")
    }

    fn navigation_icon(&self) -> &str {
        "ticket"
    }

    fn navigation_group(&self) -> Option<&str> {
        Some("Shop")
    }

    fn navigation_sort(&self) -> i32 {
        3
    }

    /// Coupons have no page of their own: rows open the edit modal.
    fn can_view(&self, _viewer: &Viewer, _record: &Map<String, Value>) -> bool {
        false
    }

    /// Only staff, with an `@example.com` address, create coupons, or copy them.
    fn can_create(&self, viewer: &Viewer) -> bool {
        viewer
            .user::<User>()
            .is_some_and(|user| user.email.ends_with("@example.com"))
    }

    fn form(&self, form: Form) -> Form {
        form.columns(2).schema([
            TextInput::make("code")
                .required()
                .max_length(32)
                .unique()
                .prefix_icon("ticket")
                .autocomplete("off")
                .helper_text("What customers type at checkout, such as WINTER25."),
            TextInput::make("discount")
                .label("Discount (%)")
                .numeric()
                .required()
                .min_value(1.0)
                .max_value(100.0)
                .suffix("%"),
            DatePicker::make("expires_on").label("Expires on"),
            Toggle::make("is_active").label("Active").default(true),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("code").searchable().sortable(),
                TextColumn::make("discount").label("Discount (%)").numeric(0).sortable(),
                TextColumn::make("expires_on").label("Expires on").date().sortable(),
                IconColumn::make("is_active").label("Active").boolean(),
            ])
            .filters([TernaryFilter::make("is_active").label("Active")])
            .default_sort("code", false)
            .actions([Action::replicate()
                .label("Duplicate")
                .modal_heading("Duplicate coupon")
                .modal_submit_label("Duplicate")
                .modal_description("The copy starts inactive, with the code you give it.")
                .form([TextInput::make("code")
                    .label("New code")
                    .required()
                    .max_length(32)
                    .unique()])
                .mutate_replica(|replica, _original| {
                    replica.insert("is_active".into(), false.into());
                })])
            .empty_state_description("Create a code to give customers a discount at checkout.")
    }
}
