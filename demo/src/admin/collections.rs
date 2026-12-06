use std::sync::Arc;

use laravel::validation::Rule;
use polypanel::prelude::*;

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

    /// In the catalog cluster, with categories: `/admin/catalog/collections`.
    fn cluster(&self) -> Option<&str> {
        Some("catalog")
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
            RichEditor::make("body").label("Introduction"),
            Builder::make("content").label("Page content").blocks([
                Block::make("heading").icon("bars-3").columns(2).schema([
                    TextInput::make("text").required().max_length(120),
                    Select::make("level")
                        .options([("h2", "Large"), ("h3", "Small")])
                        .default("h2"),
                ]),
                Block::make("paragraph")
                    .icon("document-text")
                    .schema([RichEditor::make("text").required().toolbar_buttons([
                        "bold",
                        "italic",
                        "link",
                        "bulletList",
                    ])]),
                Block::make("call_to_action")
                    .label("Call to action")
                    .icon("link")
                    .columns(2)
                    .schema([
                        TextInput::make("label").required().max_length(40),
                        TextInput::make("url")
                            .label("URL")
                            .required()
                            .rule(Rule::url(["http", "https"])),
                    ]),
                Block::make("image").icon("photo").columns(2).schema([
                    FileUpload::make("image")
                        .image()
                        .directory("collections")
                        .required()
                        .max_size(2048),
                    TextInput::make("caption").max_length(120),
                ]),
            ]),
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
                TextColumn::make("description").limit(80),
                TextColumn::make("created_at").label("Created").date().sortable(),
            ])
            // Collections show as cards, two or three side by side, and load after the page.
            .content_grid([(Breakpoint::Md, 2), (Breakpoint::Xl, 3)])
            .defer_loading()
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
