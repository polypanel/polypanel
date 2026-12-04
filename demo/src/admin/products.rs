use frs::prelude::*;

pub struct ProductResource;

const CHANNELS: [(&str, &str); 3] = [
    ("web", "Web store"),
    ("retail", "Retail"),
    ("marketplace", "Marketplace"),
];

const STATUSES: [(&str, &str); 3] = [("draft", "Draft"), ("published", "Published"), ("archived", "Archived")];

impl Resource for ProductResource {
    fn model_table(&self) -> &str {
        "products"
    }

    fn navigation_icon(&self) -> &str {
        "shopping-bag"
    }

    fn navigation_group(&self) -> Option<&str> {
        Some("Shop")
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("name")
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
                    TextInput::make("name").required().max_length(255),
                    TextInput::make("sku").label("SKU").required().max_length(64).unique(),
                    Select::make("category_id")
                        .label("Category")
                        .relationship("categories", "name"),
                    Textarea::make("description").column_span_full(),
                    ColorPicker::make("color"),
                    TagsInput::make("tags").max_items(10),
                ]),
            Grid::make(1).column_span(1).schema([
                Section::make("Pricing").schema([
                    TextInput::make("price")
                        .numeric()
                        .required()
                        .min_value(0.0)
                        .step(0.01)
                        .prefix("$"),
                    TextInput::make("stock").numeric().required().min_value(0.0).default(0),
                ]),
                Section::make("Publishing").collapsible().schema([
                    Select::make("status").options(STATUSES).required().default("draft"),
                    DatePicker::make("published_at").label("Publish date"),
                    Toggle::make("is_featured")
                        .label("Featured")
                        .helper_text("Show on the storefront's home page."),
                ]),
            ]),
            Tabs::make("Details").column_span_full().tabs([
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
                    .max_items(20)
                    .schema([
                        TextInput::make("name").required().max_length(64),
                        TextInput::make("sku").label("SKU").required().max_length(64),
                        TextInput::make("price").numeric().min_value(0.0).prefix("$"),
                    ])]),
                Tab::make("Attributes")
                    .schema([KeyValue::make("attributes").helper_text("Shown in the product's specification table.")]),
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
                TextEntry::make("description").column_span_full(),
            ]),
            Section::make("Pricing").column_span(1).schema([
                TextEntry::make("price").money("USD"),
                TextEntry::make("stock").numeric(0).suffix("in stock"),
                IconEntry::make("is_featured").label("Featured"),
                TextEntry::make("published_at").label("Published").date(),
            ]),
            Tabs::make("Details").column_span_full().tabs([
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
                Tab::make("Notes").schema([TextEntry::make("notes").label("Internal notes").markdown()]),
            ]),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("name").searchable().sortable().description("sku"),
                TextColumn::make("category.name")
                    .label("Category")
                    .searchable()
                    .sortable(),
                TextColumn::make("price").money("USD").sortable(),
                TextColumn::make("stock").numeric(0).sortable(),
                TextColumn::make("status")
                    .colors([("draft", "gray"), ("published", "success"), ("archived", "danger")])
                    .sortable(),
                IconColumn::make("is_featured").label("Featured").boolean(),
                TextColumn::make("published_at")
                    .label("Published")
                    .date()
                    .sortable()
                    .toggleable(),
            ])
            .filters([
                SelectFilter::make("status").options(STATUSES),
                SelectFilter::make("category_id")
                    .label("Category")
                    .relationship("categories", "name"),
                TernaryFilter::make("is_featured").label("Featured"),
            ])
            .default_sort("name", false)
    }
}
