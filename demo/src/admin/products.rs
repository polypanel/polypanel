use laravel::db::{Values, col};
use laravel::validation::Rule;
use polypanel::notifications::{Notification, NotificationAction};
use polypanel::prelude::*;

use crate::plugins::store_tools::StarRating;

pub struct ProductResource;

const CHANNELS: [(&str, &str); 3] = [
    ("web", "Web store"),
    ("retail", "Retail"),
    ("marketplace", "Marketplace"),
];

pub(crate) const STATUSES: [(&str, &str); 3] =
    [("draft", "Draft"), ("published", "Published"), ("archived", "Archived")];

impl Resource for ProductResource {
    fn model_table(&self) -> &str {
        "products"
    }

    /// Archived products are read-only, in the edit page and in the table's editable columns.
    fn can_edit(&self, _viewer: &Viewer, record: &serde_json::Map<String, serde_json::Value>) -> bool {
        record.get("status").and_then(|status| status.as_str()) != Some("archived")
    }

    fn navigation_icon(&self) -> &str {
        "shopping-bag"
    }

    fn navigation_group(&self) -> Option<&str> {
        Some("Shop")
    }

    // The number of drafts, next to "Products" in the navigation.
    fn navigation_badge<'a>(&'a self, _viewer: &'a Viewer) -> BadgeFuture<'a> {
        Box::pin(async move {
            let drafts = polypanel::resource::query(self)
                .filter(col("status").eq("draft"))
                .count()
                .await?;
            Ok((drafts > 0).then(|| drafts.to_string()))
        })
    }

    fn navigation_badge_color(&self) -> &str {
        "warning"
    }

    fn navigation_badge_tooltip(&self) -> Option<String> {
        Some("Drafts".into())
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("name")
    }

    fn globally_searchable_attributes(&self) -> Vec<&str> {
        vec!["name", "sku", "category.name"]
    }

    fn global_search_details(&self) -> Vec<(&str, &str)> {
        vec![("Category", "category.name"), ("SKU", "sku")]
    }

    fn relations(&self) -> Vec<BelongsTo> {
        vec![BelongsTo::make("category", "categories")]
    }

    fn form(&self, form: Form) -> Form {
        form.columns(3).schema([
            Section::make("Product")
                .description("What customers see in the catalog.")
                .columns(2)
                .column_span(2)
                .schema([
                    TextInput::make("name").required().max_length(255).autofocus(),
                    TextInput::make("sku")
                        .label("SKU")
                        .required()
                        .max_length(64)
                        .unique()
                        .hint("Such as KB-001")
                        .autocomplete("off"),
                    Select::make("category_id")
                        .label("Category")
                        .relationship("categories", "name")
                        .searchable()
                        .create_option_form([
                            TextInput::make("name").required().max_length(120),
                            TextInput::make("slug")
                                .required()
                                .max_length(120)
                                .unique()
                                .helper_text("Used in the category's address."),
                        ]),
                    Select::make("collections")
                        .relationship("collections", "name")
                        .pivot("collection_product")
                        .preload()
                        .create_option_form([
                            TextInput::make("name").required().max_length(120),
                            TextInput::make("slug").required().max_length(120).unique(),
                        ]),
                    Textarea::make("description").column_span_full(),
                    ColorPicker::make("color"),
                    TagsInput::make("tags").max_items(10),
                    StarRating::make("rating"),
                    FileUpload::make("image")
                        .image()
                        .directory("products")
                        .max_size(2048)
                        .helper_text("A square photo works best."),
                ]),
            Grid::make(1).column_span(1).schema([
                Section::make("Pricing").schema([
                    Callout::make("Prices include tax")
                        .description("Customers pay the price you set here, with nothing added at checkout.")
                        .icon("information-circle"),
                    TextInput::make("price")
                        .numeric()
                        .required()
                        .min_value(0.0)
                        .step(0.01)
                        .prefix("$"),
                    TextInput::make("stock")
                        .numeric()
                        .required()
                        .min_value(0.0)
                        .default(0)
                        .suffix_icon("archive-box"),
                    // Shown, never saved: the server ignores whatever a request sends for it.
                    TextInput::make("updated_at")
                        .label("Last updated")
                        .read_only()
                        .placeholder("Not saved yet")
                        .hint_icon("clock"),
                ]),
                Section::make("Publishing").collapsible().schema([
                    Select::make("status")
                        .options(STATUSES)
                        .required()
                        .default("draft")
                        .after_state_updated(|state| {
                            // Publishing without a date publishes today.
                            if state.text("status") == Some("published") && state.get("published_at").is_none() {
                                state.set("published_at", laravel::now().strftime("%Y-%m-%d").to_string());
                            }
                        }),
                    DatePicker::make("published_at")
                        .label("Publish date")
                        .visible_when("status", "published"),
                    Toggle::make("is_featured")
                        .label("Featured")
                        .helper_text("Show on the storefront's home page."),
                ]),
            ]),
            // Reloading, or sharing the link, opens the same tab: `?tab=attributes`.
            Tabs::make("Details")
                .column_span_full()
                .persist_tab_in_query_string()
                .tabs([
                    Tab::make("Sales").columns(2).schema([
                        CheckboxList::make("channels")
                            .label("Sales channels")
                            .options(CHANNELS)
                            .min_items(1),
                        Radio::make("shipping")
                            .options([
                                ("standard", "Standard"),
                                ("express", "Express"),
                                ("pickup", "Pickup only"),
                            ])
                            .default("standard"),
                        Checkbox::make("requires_age_check")
                            .label("Requires an age check")
                            .helper_text("Customers confirm their age at checkout."),
                    ]),
                    Tab::make("Variants").schema([Repeater::make("variants")
                        .columns(3)
                        .add_action_label("Add variant")
                        // Each item is titled by its name and SKU, and can be copied.
                        .item_label(":name (:sku)")
                        .cloneable()
                        .max_items(20)
                        .schema([
                            TextInput::make("name")
                                .required()
                                .max_length(64)
                                .live_on_blur()
                                .after_state_updated(|state| {
                                    // A variant without a SKU gets the product's, with its name:
                                    // "KB-001" and "Red" make "KB-001-RED". `../` reaches the product.
                                    let blank = state.text("sku").is_none_or(|sku| sku.trim().is_empty());
                                    if let (true, Some(name), Some(product)) =
                                        (blank, state.text("name"), state.text("../sku"))
                                    {
                                        let sku = format!("{product}-{}", crate::admin::sku_part(name));
                                        state.set("sku", sku);
                                    }
                                }),
                            TextInput::make("sku").label("SKU").required().max_length(64),
                            TextInput::make("price").numeric().min_value(0.0).prefix("$"),
                            Toggle::make("on_sale").label("On sale"),
                            TextInput::make("sale_price")
                                .numeric()
                                .required()
                                .min_value(0.0)
                                .prefix("$")
                                .visible_when("on_sale", true),
                            FileUpload::make("photo")
                                .image()
                                .directory("variants")
                                .max_size(2048)
                                .column_span_full(),
                        ])]),
                    Tab::make("Price tiers").schema([Repeater::make("price_tiers")
                        .label("Quantity discounts")
                        .table()
                        .add_action_label("Add tier")
                        .max_items(5)
                        .schema([
                            TextInput::make("min_quantity")
                                .label("From quantity")
                                .numeric()
                                .required()
                                .min_value(2.0),
                            TextInput::make("price")
                                .label("Unit price")
                                .numeric()
                                .required()
                                .min_value(0.0)
                                .prefix("$"),
                        ])]),
                    Tab::make("Attributes").schema([
                        KeyValue::make("attributes").helper_text("Shown in the product's specification table.")
                    ]),
                    Tab::make("Attachments").schema([FileUpload::make("attachments")
                        .multiple()
                        .directory("product-files")
                        .accepted_file_types(["application/pdf", ".pdf"])
                        .max_size(5120)
                        .max_items(5)
                        .helper_text("Manuals and spec sheets, as PDF files.")]),
                    Tab::make("SEO").has_one("product_seo").columns(2).schema([
                        TextInput::make("url_handle")
                            .label("URL handle")
                            .max_length(120)
                            .unique()
                            .helper_text("The last part of the product's storefront address."),
                        TextInput::make("meta_title").max_length(70),
                        Textarea::make("meta_description").max_length(160).column_span_full(),
                    ]),
                    Tab::make("Notes").schema([MarkdownEditor::make("notes").label("Internal notes")]),
                ]),
        ])
    }

    fn infolist(&self, infolist: Infolist) -> Infolist {
        infolist.columns(3).schema([
            Section::make("Product").columns(2).column_span(2).schema([
                TextEntry::make("name"),
                TextEntry::make("sku").label("SKU").copyable(),
                TextEntry::make("category.name")
                    .label("Category")
                    .placeholder("Uncategorized"),
                TextEntry::make("status").colors([("draft", "gray"), ("published", "success"), ("archived", "danger")]),
                ColorEntry::make("color").copyable(),
                TextEntry::make("tags").list(),
                TextEntry::make("collections")
                    .list()
                    .relationship("collections", "name")
                    .placeholder("In no collection"),
                StarRating::entry("rating"),
                ImageEntry::make("image"),
                TextEntry::make("description").column_span_full(),
            ]),
            Section::make("Pricing").column_span(1).schema([
                TextEntry::make("price").money("USD"),
                TextEntry::make("stock").numeric(0).suffix("in stock"),
                IconEntry::make("is_featured").label("Featured"),
                TextEntry::make("published_at").label("Published").date(),
            ]),
            Tabs::make("Details")
                .column_span_full()
                .persist_tab_in_query_string()
                .tabs([
                    Tab::make("Sales").columns(3).schema([
                        TextEntry::make("channels")
                            .label("Sales channels")
                            .list()
                            .options(CHANNELS),
                        TextEntry::make("shipping").options([
                            ("standard", "Standard"),
                            ("express", "Express"),
                            ("pickup", "Pickup only"),
                        ]),
                        IconEntry::make("requires_age_check").label("Age check"),
                    ]),
                    Tab::make("Variants").schema([RepeatableEntry::make("variants").schema([
                        TextEntry::make("name"),
                        TextEntry::make("sku").label("SKU"),
                        TextEntry::make("price").money("USD"),
                    ])]),
                    Tab::make("Attributes").schema([KeyValueEntry::make("attributes")]),
                    // The same attributes, as the JSON the column stores.
                    Tab::make("JSON").schema([CodeEntry::make("attributes")
                        .label("Attributes")
                        .language("json")
                        .placeholder("No attributes")]),
                    Tab::make("Attachments").schema([FileEntry::make("attachments")]),
                    Tab::make("SEO").columns(2).schema([
                        TextEntry::make("url_handle").label("URL handle").placeholder("Not set"),
                        TextEntry::make("meta_title").placeholder("Not set"),
                        TextEntry::make("meta_description")
                            .placeholder("Not set")
                            .column_span_full(),
                    ]),
                    Tab::make("Notes").schema([
                        Callout::make("Staff only")
                            .description("Customers never see these notes.")
                            .color("warning")
                            .icon("eye-slash"),
                        TextEntry::make("notes").label("Internal notes").markdown().into(),
                    ]),
                    Tab::make("Reviews").schema([EmptyState::make("No reviews yet")
                        .description("Reviews customers leave in the storefront show here.")
                        .icon("chat-bubble-left-right")]),
                    Tab::make("About").schema([Flex::make().schema([
                        Image::make("/images/logo.svg", "PolyPanel Store").prop("height", 64),
                        Html::make(
                            "<p>Sold by <strong>PolyPanel Store</strong>. Questions? \
                         <a href=\"https://example.com/support\">Contact support</a>.</p>\
                         <script>alert('never runs')</script>",
                        ),
                        Text::make("Prices and stock refresh every half minute on the list.").color("gray"),
                    ])]),
                ]),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .exportable()
            .importer(
                Importer::make()
                    .columns([
                        ImportColumn::make("name")
                            .required()
                            .rules([Rule::max_length(255)])
                            .guess(["product", "title"])
                            .example("Desk Lamp"),
                        ImportColumn::make("sku")
                            .label("SKU")
                            .required()
                            .rules([Rule::max_length(64)])
                            .guess(["code"])
                            .example("DL-010"),
                        ImportColumn::make("category_id")
                            .label("Category")
                            .relationship("categories", "name")
                            .example("Accessories"),
                        ImportColumn::make("price")
                            .numeric()
                            .required()
                            .rules([Rule::min_value(0)])
                            .example("39.90"),
                        ImportColumn::make("stock")
                            .integer()
                            .rules([Rule::min_value(0)])
                            .guess(["quantity", "qty"])
                            .example("25"),
                        ImportColumn::make("status")
                            .rules([Rule::one_of(STATUSES.map(|(value, _)| value))])
                            .example("draft"),
                        ImportColumn::make("is_featured")
                            .label("Featured")
                            .boolean()
                            .example("no"),
                    ])
                    // A row with a known SKU updates that product.
                    .update_existing("sku")
                    .max_rows(5000)
                    // An empty status or stock cell means a draft that's out of stock.
                    .before_save(|row| {
                        if row.get("status").is_some_and(serde_json::Value::is_null) {
                            row.insert("status".into(), "draft".into());
                        }
                        if row.get("stock").is_some_and(serde_json::Value::is_null) {
                            row.insert("stock".into(), 0.into());
                        }
                    }),
            )
            .columns([
                ImageColumn::make("image").label("").circular(),
                TextColumn::make("name")
                    .searchable()
                    .searchable_individually()
                    .sortable()
                    .description("sku"),
                TextColumn::make("category.name")
                    .label("Category")
                    .searchable()
                    .searchable_individually()
                    .sortable(),
                TextColumn::make("price")
                    .money("USD")
                    .sortable()
                    .align_end()
                    .group("Inventory")
                    .summarize(Summary::average()),
                TextInputColumn::make("stock")
                    .input_type("number")
                    .rules([Rule::required(), Rule::min_value(0)])
                    .sortable()
                    .group("Inventory")
                    .summarize(Summary::sum().label("Total")),
                StarRating::column("rating")
                    .sortable()
                    .toggleable()
                    .visible_from(Breakpoint::Xl),
                ColorColumn::make("color").toggleable().visible_from(Breakpoint::Xl),
                SelectColumn::make("status")
                    .options(STATUSES)
                    .rules([Rule::required()])
                    .sortable(),
                ToggleColumn::make("is_featured")
                    .label("Featured")
                    .align_center()
                    .tooltip("Featured products show first in the storefront."),
                TextColumn::make("published_at")
                    .label("Published")
                    .date()
                    .sortable()
                    .toggleable(),
                TextColumn::make("updated_at")
                    .label("Updated")
                    .since()
                    .sortable()
                    .toggleable()
                    .visible_from(Breakpoint::Xl),
            ])
            // Cards on phones and tablets, rows and columns from `lg` up; stock moves, so the rows
            // refresh every half minute.
            .layout(Split::from(Breakpoint::Lg))
            .poll(30)
            .filters([
                SelectFilter::make("status").options(STATUSES).multiple(),
                SelectFilter::make("category_id")
                    .label("Category")
                    .relationship("categories", "name"),
                TernaryFilter::make("is_featured").label("Featured"),
                DateFilter::make("published_at").label("Published"),
                QueryBuilder::make("rules").label("Advanced").constraints([
                    TextConstraint::make("name"),
                    TextConstraint::make("sku").label("SKU"),
                    NumberConstraint::make("price"),
                    NumberConstraint::make("stock"),
                    DateConstraint::make("published_at").label("Publish date"),
                    BooleanConstraint::make("is_featured").label("Featured"),
                    SelectConstraint::make("status").options(STATUSES),
                    RelationshipConstraint::make("category_id", "categories", "name").label("Category"),
                ]),
                Filter::make("price")
                    .form([
                        TextInput::make("min").label("Minimum price").numeric().prefix("$"),
                        TextInput::make("max").label("Maximum price").numeric().prefix("$"),
                    ])
                    .query(|data| {
                        let mut conditions = Vec::new();
                        if let Some(min) = data.number("min") {
                            conditions.push(data.column("price").ge(min));
                        }
                        if let Some(max) = data.number("max") {
                            conditions.push(data.column("price").le(max));
                        }
                        conditions
                    }),
            ])
            .groups([
                Group::make("category.name").label("Category").collapsible(),
                Group::make("status").options(STATUSES),
                Group::make("published_at").label("Publish date").date(),
            ])
            .empty_state_description("Products you add show here, ready to sell.")
            .empty_state_icon("shopping-bag")
            .persist_state()
            .default_sort("name", false)
            .actions([
                // An icon in the row, with its label as the tooltip, rather than in the row's menu.
                Action::make("publish")
                    .icon("check-circle")
                    .color("success")
                    .icon_button()
                    .requires_confirmation()
                    .modal_description("The product will show in the storefront right away.")
                    .visible(|record| record.get("status").and_then(|status| status.as_str()) != Some("published"))
                    .success_notification("Product published.")
                    .action(|context| async move {
                        context.query().update(Values::new().set("status", "published")).await?;
                        // A note under the bell too, with a link to the product.
                        if let (Some(record), Some(user)) = (context.record(), context.viewer().id()) {
                            let name = record.get("name").and_then(|name| name.as_str()).unwrap_or_default();
                            let id = record.get("id").cloned().unwrap_or_default();
                            Notification::make()
                                .title("Product published")
                                .body(name)
                                .success()
                                .actions([
                                    NotificationAction::make("view")
                                        .label("View product")
                                        .url(format!("/admin/products/{id}"))
                                        .mark_as_read(),
                                    NotificationAction::make("storefront")
                                        .label("Open storefront")
                                        .url("/")
                                        .open_url_in_new_tab(),
                                ])
                                .send_to(user.clone())
                                .await?;
                        }
                        Ok(())
                    }),
                Action::make("restock")
                    .icon("archive-box")
                    .color("gray")
                    // Its form opens in a panel at the side of the screen.
                    .slide_over()
                    .modal_submit_label("Restock")
                    .form([
                        // A live field in an action's form: picking a box size fills the quantity.
                        Select::make("box")
                            .label("Box size")
                            .options([("12", "Box of 12"), ("24", "Box of 24"), ("100", "Pallet of 100")])
                            .live()
                            .after_state_updated(|state| {
                                if let Some(size) = state.text("box").and_then(|size| size.parse::<i64>().ok()) {
                                    state.set("quantity", size);
                                }
                            }),
                        TextInput::make("quantity")
                            .numeric()
                            .required()
                            .min_value(1.0)
                            .max_value(10000.0),
                    ])
                    .success_notification("Stock updated.")
                    .action(|context| async move {
                        let current = context
                            .record()
                            .and_then(|record| record.get("stock")?.as_i64())
                            .unwrap_or(0);
                        let added = context.get("quantity").and_then(number).unwrap_or(0);
                        context
                            .query()
                            .update(Values::new().set("stock", current + added))
                            .await?;
                        Ok(())
                    }),
                // An upload in an action's form: the file joins the product's attachments.
                Action::make("attach_file")
                    .label("Attach file")
                    .icon("paper-clip")
                    .color("gray")
                    .modal_submit_label("Add file")
                    .visible(|record| record.get("status").and_then(|status| status.as_str()) != Some("archived"))
                    .form([FileUpload::make("file")
                        .directory("product-files")
                        .accepted_file_types(["application/pdf", ".pdf"])
                        .max_size(5120)
                        .required()
                        .helper_text("A manual or spec sheet, as a PDF file.")])
                    .success_notification("File attached.")
                    .action(|context| async move {
                        let Some(file) = context.get("file").and_then(|file| file.as_str()).map(str::to_owned) else {
                            return Ok(());
                        };
                        let mut files: Vec<serde_json::Value> =
                            match context.record().and_then(|record| record.get("attachments")) {
                                Some(serde_json::Value::Array(items)) => items.clone(),
                                Some(serde_json::Value::String(text)) => serde_json::from_str(text).unwrap_or_default(),
                                _ => Vec::new(),
                            };
                        files.push(file.into());
                        let files = serde_json::Value::Array(files).to_string();
                        context.query().update(Values::new().set("attachments", files)).await?;
                        Ok(())
                    }),
                // A copy for a variant: a new name and SKU, unpublished, with the same details,
                // images, and collections.
                Action::replicate()
                    .modal_description("The copy starts as a draft, with the same details, images, and collections.")
                    .form([
                        TextInput::make("name").label("New name").required().max_length(255),
                        TextInput::make("sku")
                            .label("New SKU")
                            .required()
                            .max_length(64)
                            .unique(),
                    ])
                    // The SEO handle is unique, so the copy starts without one.
                    .excluding(["published_at", "rating", "url_handle"])
                    .mutate_replica(|replica, _original| {
                        replica.insert("status".into(), "draft".into());
                        replica.insert("is_featured".into(), false.into());
                    }),
            ])
            // Two bulk actions behind one "Featured" menu on the bulk bar.
            .bulk_action_group(
                ActionGroup::make([
                    Action::make("feature")
                        .label("Mark as featured")
                        .icon("check-circle")
                        .success_notification("Products featured.")
                        .action(|context| async move {
                            context.query().update(Values::new().set("is_featured", true)).await?;
                            Ok(())
                        }),
                    Action::make("unfeature")
                        .label("Remove from featured")
                        .icon("x-circle")
                        .color("danger")
                        .success_notification("Products removed from featured.")
                        .action(|context| async move {
                            context.query().update(Values::new().set("is_featured", false)).await?;
                            Ok(())
                        }),
                ])
                .label("Featured")
                .icon("check-circle"),
            )
            .bulk_actions([Action::make("change_status")
                .icon("pencil-square")
                .color("gray")
                .form([Select::make("status").options(STATUSES).required()])
                .action(|context| async move {
                    let status = context
                        .get("status")
                        .and_then(|status| status.as_str())
                        .unwrap_or("draft")
                        .to_owned();
                    context.query().update(Values::new().set("status", status)).await?;
                    Ok(())
                })])
            .header_actions([Action::make("quick_add")
                .label("Quick add")
                .icon("plus")
                .color("gray")
                .key_bindings(["mod+shift+a"])
                .modal_width("2xl")
                .modal_description("Add a draft product in two steps.")
                .modal_submit_label("Add product")
                .form([Wizard::make().steps([
                    Step::make("Product").schema([
                        TextInput::make("name").required().max_length(255),
                        TextInput::make("sku").label("SKU").required().max_length(64).unique(),
                    ]),
                    Step::make("Stock").columns(2).schema([
                        TextInput::make("price").numeric().required().min_value(0.0).prefix("$"),
                        TextInput::make("stock").numeric().required().min_value(0.0).default(0),
                    ]),
                ])])
                .success_notification("Product added.")
                .action(|context| async move {
                    let now = laravel::now();
                    let price = context.get("price").and_then(decimal).unwrap_or(0.0);
                    let stock = context.get("stock").and_then(number).unwrap_or(0);
                    context
                        .table()
                        .insert(
                            Values::new()
                                .set(
                                    "name",
                                    context.get("name").and_then(|name| name.as_str()).unwrap_or_default(),
                                )
                                .set(
                                    "sku",
                                    context.get("sku").and_then(|sku| sku.as_str()).unwrap_or_default(),
                                )
                                .set("price", price)
                                .set("stock", stock)
                                .set("status", "draft")
                                .set("created_at", &now)
                                .set("updated_at", &now),
                        )
                        .await?;
                    Ok(())
                })])
            // Rarely used tools, behind one menu in the header.
            .header_action_group(
                ActionGroup::make([
                    // A select in the header: choosing a status features every product in it.
                    Action::select("feature_status", STATUSES)
                        .label("Feature all…")
                        .success_notification("Products featured.")
                        .action(|context| async move {
                            let status = context
                                .get("value")
                                .and_then(|value| value.as_str())
                                .unwrap_or_default()
                                .to_owned();
                            context
                                .table()
                                .filter(col("status").eq(status))
                                .update(Values::new().set("is_featured", true))
                                .await?;
                            Ok(())
                        }),
                    Action::make("archive_drafts")
                        .icon("archive-box")
                        .color("danger")
                        .requires_confirmation()
                        .modal_description("Every draft product will be archived.")
                        .success_notification("Drafts archived.")
                        .action(|context| async move {
                            context
                                .table()
                                .filter(col("status").eq("draft"))
                                .update(Values::new().set("status", "archived"))
                                .await?;
                            Ok(())
                        }),
                ])
                .label("Tools")
                .icon("cog-6-tooth"),
            )
    }
}

/// A number from a JSON number or numeric string.
fn decimal(value: &serde_json::Value) -> Option<f64> {
    match value {
        serde_json::Value::Number(number) => number.as_f64(),
        serde_json::Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// A whole number from a JSON number or numeric string.
fn number(value: &serde_json::Value) -> Option<i64> {
    match value {
        serde_json::Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|float| float as i64)),
        serde_json::Value::String(text) => text.trim().parse::<f64>().ok().map(|float| float as i64),
        _ => None,
    }
}
