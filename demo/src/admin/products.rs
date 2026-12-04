use frs::prelude::*;

pub struct ProductResource;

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
