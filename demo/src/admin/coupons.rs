use laravel::db::col;
use laravel::validation::InvalidInput;
use polypanel::prelude::*;
use serde_json::{Map, Value};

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

    /// Only one active coupon may take half off or more. The rule is checked once the coupon is
    /// saved, so it counts the coupon itself; the panel's database transactions undo the save
    /// when it fails.
    fn after_create<'a>(&'a self, _record: &'a Map<String, Value>, _viewer: &'a Viewer) -> HookFuture<'a> {
        Box::pin(one_big_discount())
    }

    fn after_save<'a>(&'a self, _record: &'a Map<String, Value>, _viewer: &'a Viewer) -> HookFuture<'a> {
        Box::pin(one_big_discount())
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

    /// Only staff change coupons, from the form or the table's checkboxes.
    fn can_edit(&self, viewer: &Viewer, _record: &Map<String, Value>) -> bool {
        self.can_create(viewer)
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
            Slider::make("discount")
                .label("Discount (%)")
                .required()
                .min_value(5.0)
                .max_value(100.0)
                .step(5.0)
                .default(10),
            DatePicker::make("expires_on").label("Expires on"),
            Toggle::make("is_active").label("Active").default(true),
            ToggleButtons::make("channel")
                .options([("online", "Online"), ("in_store", "In store"), ("both", "Both")])
                .icons([
                    ("online", "globe-alt"),
                    ("in_store", "shopping-bag"),
                    ("both", "squares-2x2"),
                ])
                .colors([("online", "info"), ("in_store", "warning"), ("both", "success")])
                .default("online"),
            ToggleButtons::make("days")
                .label("Works on")
                .multiple()
                .options(DAYS)
                .helper_text("Leave all off for every day."),
            OneTimeCodeInput::make("pin")
                .label("Cashier PIN")
                .length(4)
                .visible_when_in("channel", ["in_store", "both"])
                .helper_text("Asked for at the till before the discount applies."),
            MorphToSelect::make("target")
                .label("Applies to")
                .types([
                    MorphType::make("products").title_attribute("name"),
                    MorphType::make("categories").title_attribute("name"),
                ])
                .helper_text("Leave empty for the whole order."),
            TableSelect::make("gift_product_id")
                .label("Free gift")
                .relationship("products", "name")
                .table_columns([("sku", "SKU"), ("price", "Price"), ("stock", "Stock")]),
            CodeEditor::make("conditions")
                .language("json")
                .rows(5)
                .column_span_full()
                .helper_text("Extra checkout conditions, as JSON: {\"min_total\": 100}."),
            Repeater::make("bundle")
                .label("Bundled items")
                .column_span_full()
                .add_action_label("Add item")
                .schema([
                    MorphToSelect::make("item").required().types([
                        MorphType::make("products").title_attribute("name"),
                        MorphType::make("collections").title_attribute("name"),
                    ]),
                    Slider::make("quantity")
                        .required()
                        .min_value(1.0)
                        .max_value(10.0)
                        .default(1),
                ]),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("code").searchable().sortable(),
                TextColumn::make("discount")
                    .label("Discount (%)")
                    .numeric(0)
                    .sortable()
                    .align_end()
                    .tooltip(":value% off the order"),
                TextColumn::make("expires_on")
                    .label("Expires")
                    .date()
                    .since()
                    .sortable(),
                CheckboxColumn::make("is_active").label("Active").align_center(),
                TextColumn::make("created_at").label("Created").since().toggleable(),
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

/// The days a coupon can work on.
const DAYS: [(&str, &str); 7] = [
    ("mon", "Mon"),
    ("tue", "Tue"),
    ("wed", "Wed"),
    ("thu", "Thu"),
    ("fri", "Fri"),
    ("sat", "Sat"),
    ("sun", "Sun"),
];

/// Fails when more than one active coupon takes 50% or more.
async fn one_big_discount() -> laravel::Result<()> {
    let big = polypanel::resource::query(&CouponResource)
        .filter(col("is_active").eq(true))
        .filter(col("discount").ge(50))
        .count()
        .await?;
    if big > 1 {
        return Err(InvalidInput::new()
            .with("discount", "Only one active coupon can take 50% or more.")
            .into());
    }
    Ok(())
}
