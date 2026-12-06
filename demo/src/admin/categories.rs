use std::sync::Arc;

use polypanel::prelude::*;
use serde_json::{Map, Value};

use crate::models::User;

pub struct CategoryResource;

impl Resource for CategoryResource {
    fn model_table(&self) -> &str {
        "categories"
    }

    fn navigation_icon(&self) -> &str {
        "tag"
    }

    /// In the catalog cluster, with collections: `/admin/catalog/categories`.
    fn cluster(&self) -> Option<&str> {
        Some("catalog")
    }

    fn navigation_sort(&self) -> i32 {
        1
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("name")
    }

    fn relation_managers(&self) -> Vec<Arc<dyn RelationManager>> {
        vec![Arc::new(ProductsRelationManager)]
    }

    /// Only staff, with an `@example.com` address, add categories. People who sign up on the
    /// registration page can browse them.
    fn can_create(&self, viewer: &Viewer) -> bool {
        viewer
            .user::<User>()
            .is_some_and(|user| user.email.ends_with("@example.com"))
    }

    fn mutate_before_create(&self, data: &mut Map<String, Value>, _viewer: &Viewer) {
        fill_slug(data);
    }

    fn mutate_before_save(&self, data: &mut Map<String, Value>, _record: &Map<String, Value>, _viewer: &Viewer) {
        fill_slug(data);
    }

    /// The category's details, and its products in a tab of their own.
    fn infolist(&self, infolist: Infolist) -> Infolist {
        infolist.schema([Tabs::make("Category").persist_tab_in_query_string().tabs([
            Tab::make("Details").columns(2).schema([
                TextEntry::make("name"),
                TextEntry::make("slug"),
                TextEntry::make("description")
                    .placeholder("No description")
                    .column_span_full(),
                IconEntry::make("is_visible").label("Visible to customers"),
            ]),
            Tab::make("Products").schema([RelationTable::make("products")]),
        ])])
    }

    fn form(&self, form: Form) -> Form {
        form.schema([
            TextInput::make("name")
                .required()
                .max_length(120)
                .live_on_blur()
                .after_state_updated(|state| {
                    // Suggest a slug from the name until one is typed.
                    if state.text("slug").is_none()
                        && let Some(name) = state.text("name")
                    {
                        let slug = slugify(name);
                        state.set("slug", slug);
                    }
                }),
            TextInput::make("slug")
                .max_length(120)
                .unique()
                .helper_text("Used in storefront URLs. Leave blank to make one from the name."),
            Textarea::make("description").column_span_full(),
            Toggle::make("is_visible").label("Visible to customers").default(true),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("name").searchable().sortable(),
                TextColumn::make("slug").searchable(),
                IconColumn::make("is_visible").label("Visible").boolean(),
                TextColumn::make("updated_at")
                    .label("Last updated")
                    .date_time()
                    .sortable(),
            ])
            .filters([TernaryFilter::make("is_visible").label("Visibility")])
            // A category's row lists its products.
            .record_url(|record| {
                let id = record.get("id")?;
                Some(format!("/admin/products?filters[category_id]={id}"))
            })
            .reorderable("sort_order")
            .default_sort("sort_order", false)
    }
}

/// The category's products, managed from the category's edit page.
pub struct ProductsRelationManager;

impl RelationManager for ProductsRelationManager {
    fn relationship(&self) -> &str {
        "products"
    }

    fn related_table(&self) -> &str {
        "products"
    }

    fn foreign_key(&self) -> &str {
        "category_id"
    }

    /// Products without a category can be put in this one, and products taken out of it.
    fn associates(&self) -> bool {
        true
    }

    /// Only staff, with an `@example.com` address, move products between categories.
    fn can_associate(&self, viewer: &Viewer, _owner: &Map<String, Value>) -> bool {
        viewer
            .user::<User>()
            .is_some_and(|user| user.email.ends_with("@example.com"))
    }

    /// Published products stay in their category: unpublish one before taking it out.
    fn can_dissociate(&self, viewer: &Viewer, owner: &Map<String, Value>, record: &Map<String, Value>) -> bool {
        self.can_associate(viewer, owner) && record.get("status").and_then(Value::as_str) != Some("published")
    }

    fn form(&self, form: Form) -> Form {
        form.columns(2).schema([
            TextInput::make("name")
                .required()
                .max_length(255)
                .live_on_blur()
                .after_state_updated(|state| {
                    // A live field in a relation manager's form: a SKU from the name.
                    let blank = state.text("sku").is_none_or(|sku| sku.trim().is_empty());
                    if let (true, Some(name)) = (blank, state.text("name")) {
                        let sku = crate::admin::sku_part(name);
                        state.set("sku", sku);
                    }
                }),
            TextInput::make("sku").label("SKU").required().max_length(64).unique(),
            TextInput::make("price")
                .numeric()
                .required()
                .min_value(0.0)
                .step(0.01)
                .prefix("$"),
            TextInput::make("stock").numeric().required().min_value(0.0).default(0),
            Select::make("status")
                .options(crate::admin::products::STATUSES)
                .required()
                .default("draft"),
            Toggle::make("is_featured").label("Featured"),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("name").searchable().sortable().description("sku"),
                TextColumn::make("price").money("USD").sortable(),
                TextColumn::make("stock").numeric(0).sortable(),
                TextColumn::make("status")
                    .colors([("draft", "gray"), ("published", "success"), ("archived", "danger")])
                    .sortable(),
            ])
            .filters([SelectFilter::make("status").options(crate::admin::products::STATUSES)])
            .default_sort("name", false)
            .per_page(5)
    }
}

/// Make a slug from the name when the slug was left blank, as "Gaming Chairs" to "gaming-chairs".
fn fill_slug(data: &mut Map<String, Value>) {
    let blank = data
        .get("slug")
        .and_then(Value::as_str)
        .is_none_or(|slug| slug.trim().is_empty());
    if blank && let Some(name) = data.get("name").and_then(Value::as_str) {
        data.insert("slug".to_owned(), Value::String(slugify(name)));
    }
}

/// "Gaming Chairs" → "gaming-chairs".
fn slugify(name: &str) -> String {
    name.to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
