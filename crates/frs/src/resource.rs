//! The `Resource` trait: one database table managed through a list, create, and edit page.

use crate::forms::Form;
use crate::infolists::Infolist;
use crate::relationships::BelongsTo;
use crate::tables::Table;

/// A table that a panel manages. Implement [`form`](Self::form) and [`table`](Self::table); every
/// other method has a default derived from [`model_table`](Self::model_table).
///
/// ```ignore
/// use frs::prelude::*;
///
/// pub struct ProductResource;
///
/// impl Resource for ProductResource {
///     fn model_table(&self) -> &str {
///         "products"
///     }
///
///     fn form(&self, form: Form) -> Form {
///         form.schema([
///             TextInput::make("name").required().max_length(255),
///             TextInput::make("price").numeric().prefix("$"),
///         ])
///     }
///
///     fn table(&self, table: Table) -> Table {
///         table.columns([
///             TextColumn::make("name").searchable().sortable(),
///             TextColumn::make("price").money("USD").sortable(),
///         ])
///     }
/// }
/// ```
pub trait Resource: Send + Sync + 'static {
    /// The database table this resource manages.
    fn model_table(&self) -> &str;

    fn form(&self, form: Form) -> Form;

    fn table(&self, table: Table) -> Table;

    /// The entries of the view page. Left empty, the view page mirrors the form.
    fn infolist(&self, infolist: Infolist) -> Infolist {
        infolist
    }

    /// Relationships that table columns may read through, as `category.name`.
    fn relations(&self) -> Vec<BelongsTo> {
        Vec::new()
    }

    /// The URL segment, such as `products` in `/admin/products`.
    fn slug(&self) -> String {
        self.model_table().replace('_', "-")
    }

    /// The singular label, such as "Product".
    fn model_label(&self) -> String {
        crate::headline(&crate::singular(self.model_table()))
    }

    /// The plural label, such as "Products".
    fn plural_model_label(&self) -> String {
        crate::headline(self.model_table())
    }

    /// A column whose value names a record in titles, such as "Edit Keyboard".
    fn record_title_attribute(&self) -> Option<&str> {
        None
    }

    fn primary_key(&self) -> &str {
        "id"
    }

    /// Whether to fill `created_at` and `updated_at` on writes.
    fn timestamps(&self) -> bool {
        true
    }

    /// A Heroicons outline name, such as `shopping-bag`.
    fn navigation_icon(&self) -> &str {
        "rectangle-stack"
    }

    fn navigation_group(&self) -> Option<&str> {
        None
    }

    fn navigation_sort(&self) -> i32 {
        0
    }

    /// Whether records have a read-only view page.
    fn can_view(&self) -> bool {
        true
    }

    fn can_create(&self) -> bool {
        true
    }

    fn can_edit(&self) -> bool {
        true
    }

    fn can_delete(&self) -> bool {
        true
    }
}
