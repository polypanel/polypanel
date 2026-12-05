use std::sync::Arc;

use tram::prelude::*;

use crate::admin::categories::ProductsRelationManager;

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
        ])
    }

    fn relation_managers(&self) -> Vec<Arc<dyn RelationManager>> {
        vec![Arc::new(CollectionProductsRelationManager)]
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

/// The collection's products, through the `collection_product` pivot: attach existing products,
/// detach them, or create new ones in the collection. The form and table are the category's.
pub struct CollectionProductsRelationManager;

impl RelationManager for CollectionProductsRelationManager {
    fn relationship(&self) -> &str {
        "products"
    }

    fn related_table(&self) -> &str {
        "products"
    }

    fn pivot_table(&self) -> Option<&str> {
        Some("collection_product")
    }

    /// The pivot's column that points to the collection.
    fn foreign_key(&self) -> &str {
        "collection_id"
    }

    fn form(&self, form: Form) -> Form {
        ProductsRelationManager.form(form)
    }

    fn table(&self, table: Table) -> Table {
        ProductsRelationManager.table(table)
    }
}
