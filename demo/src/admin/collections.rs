use tram::prelude::*;

/// Hand-picked groups of products, such as a sale: many-to-many with products.
pub struct CollectionResource;

impl Resource for CollectionResource {
    fn model_table(&self) -> &str {
        "collections"
    }

    fn navigation_icon(&self) -> &str {
        "rectangle-stack"
    }

    fn navigation_group(&self) -> Option<&str> {
        Some("Shop")
    }

    fn navigation_sort(&self) -> i32 {
        2
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("name")
    }

    fn form(&self, form: Form) -> Form {
        form.schema([
            TextInput::make("name").required().max_length(120),
            TextInput::make("slug").required().max_length(120).unique(),
            Textarea::make("description").column_span_full(),
            Select::make("products")
                .relationship("products", "name")
                .pivot("collection_product")
                .helper_text("The products in this collection.")
                .column_span_full(),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("name").searchable().sortable(),
                TextColumn::make("slug").searchable(),
                TextColumn::make("created_at").label("Created").date().sortable(),
            ])
            .default_sort("name", false)
    }
}
