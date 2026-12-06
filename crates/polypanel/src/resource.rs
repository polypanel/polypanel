//! The `Resource` trait: one database table managed through a list, create, and edit page.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::auth::{HookFuture, Viewer, done};
use crate::forms::Form;
use crate::infolists::Infolist;
use crate::relation_managers::RelationManager;
use crate::relationships::BelongsTo;
use crate::structure::{ParentResource, RecordPage, RelationGroup};
use crate::tables::Table;

/// A future returned by [`Resource::navigation_badge`] and
/// [`CustomPage::navigation_badge`](crate::pages::CustomPage::navigation_badge).
pub type BadgeFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Option<String>>> + Send + 'a>>;

/// No badge, the default of [`Resource::navigation_badge`].
pub fn no_badge<'a>() -> BadgeFuture<'a> {
    Box::pin(async { Ok(None) })
}

/// A query on the resource's table, with only the current tenant's records in a tenant panel,
/// and without trashed records when the resource [soft deletes](Resource::soft_deletes).
pub fn query(resource: &(impl Resource + ?Sized)) -> laravel::db::Builder {
    let table = resource.model_table();
    let builder = crate::record::table(table);
    if resource.soft_deletes() {
        builder.filter(laravel::db::col(format!("{table}.deleted_at")).is_null())
    } else {
        builder
    }
}

/// A table that a panel manages. Implement [`form`](Self::form) and [`table`](Self::table); every
/// other method has a default derived from [`model_table`](Self::model_table).
///
/// ```ignore
/// use polypanel::prelude::*;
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

    /// Tables of related records shown below the edit form and the infolist, such as a category's
    /// products.
    fn relation_managers(&self) -> Vec<Arc<dyn RelationManager>> {
        Vec::new()
    }

    /// Relation managers to show together, under one tab, such as an order's items and payments.
    /// Managers in no group keep a tab of their own.
    fn relation_groups(&self) -> Vec<RelationGroup> {
        Vec::new()
    }

    /// The [cluster](crate::Cluster) the resource belongs to, by slug: it's then served under the
    /// cluster's URL, as `/admin/catalog/categories`, and listed in the cluster's sub-navigation
    /// instead of the panel's.
    fn cluster(&self) -> Option<&str> {
        None
    }

    /// The resource whose records own this one's, for a nested resource served under a parent
    /// record, as `/admin/customers/1/addresses`. Its queries only see the parent's records, new
    /// records get the parent's key, and only those who may view the parent reach it. A nested
    /// resource is left out of the navigation and global search: link to it with
    /// [`RecordPage::nested`] in the parent's [record sub-navigation](Self::record_sub_navigation).
    fn parent(&self) -> Option<ParentResource> {
        None
    }

    /// Links beside a record's pages, such as its view and edit pages, a page of its related
    /// records, and a nested resource's records. Links the viewer may not open are left out.
    fn record_sub_navigation(&self) -> Vec<RecordPage> {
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

    /// Whether the resource is managed from its list page alone: creating and editing open the
    /// form in a modal, and the create and edit pages lead back to the list with that modal open.
    /// Suits small tables, such as categories or tags.
    fn simple(&self) -> bool {
        false
    }

    /// The columns global search looks in; the record title attribute by default. Return none to
    /// leave the resource out of global search. Dotted names search a relationship's column.
    fn globally_searchable_attributes(&self) -> Vec<&str> {
        self.record_title_attribute().into_iter().collect()
    }

    /// Columns shown under each global search result, with their labels, such as
    /// `vec![("Category", "category.name")]`.
    fn global_search_details(&self) -> Vec<(&str, &str)> {
        Vec::new()
    }

    /// The most results global search shows for this resource.
    fn global_search_limit(&self) -> u64 {
        5
    }

    /// Whether deleting fills `deleted_at` instead of removing the row. Trashed records are left
    /// out of the list until the "Trashed" filter asks for them, and can be restored or deleted
    /// for good.
    fn soft_deletes(&self) -> bool {
        false
    }

    /// Whether the table's rows belong to the panel's tenants, in a [tenant panel](crate::tenancy).
    /// Defaults to `true`; a table shared by every tenant returns `false`.
    fn scoped_to_tenant(&self) -> bool {
        true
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

    /// Whether this resource's creates, saves, deletes, and actions run in a database
    /// transaction: `None` follows the panel's
    /// [`database_transactions`](crate::PanelBuilder::database_transactions).
    fn database_transactions(&self) -> Option<bool> {
        None
    }

    /// A short text next to the resource in the navigation, such as a count of records waiting
    /// for review, worked out on every page load; `None` shows no badge. Count with
    /// [`query`], which keeps to the current tenant's records:
    ///
    /// ```ignore
    /// fn navigation_badge<'a>(&'a self, _viewer: &'a Viewer) -> BadgeFuture<'a> {
    ///     Box::pin(async move {
    ///         let drafts = polypanel::resource::query(self).filter(col("status").eq("draft")).count().await?;
    ///         Ok((drafts > 0).then(|| drafts.to_string()))
    ///     })
    /// }
    /// ```
    fn navigation_badge<'a>(&'a self, _viewer: &'a Viewer) -> BadgeFuture<'a> {
        no_badge()
    }

    /// The badge's color: `primary`, `gray`, `success`, `warning`, `danger`, or `info`.
    fn navigation_badge_color(&self) -> &str {
        "primary"
    }

    /// A tooltip on the badge, such as "Drafts waiting for review".
    fn navigation_badge_tooltip(&self) -> Option<String> {
        None
    }

    /// Whether `viewer` may see the list page and the resource in the navigation.
    fn can_view_any(&self, _viewer: &Viewer) -> bool {
        true
    }

    fn can_create(&self, _viewer: &Viewer) -> bool {
        true
    }

    /// Whether `viewer` may drag the records of a [reorderable](crate::tables::Table::reorderable)
    /// table into a new order.
    fn can_reorder(&self, _viewer: &Viewer) -> bool {
        true
    }

    /// Whether `viewer` may open a record's view page. Return `false` for every record to leave
    /// the resource without view pages.
    ///
    /// On the list page, `record` holds the table's columns and the primary key; on a record's
    /// own pages, every column.
    fn can_view(&self, _viewer: &Viewer, _record: &Map<String, Value>) -> bool {
        true
    }

    /// Whether `viewer` may edit `record`. See [`can_view`](Self::can_view) for what `record` holds.
    fn can_edit(&self, _viewer: &Viewer, _record: &Map<String, Value>) -> bool {
        true
    }

    /// Whether `viewer` may delete `record`, alone or in a bulk delete. See
    /// [`can_view`](Self::can_view) for what `record` holds.
    fn can_delete(&self, _viewer: &Viewer, _record: &Map<String, Value>) -> bool {
        true
    }

    /// Whether `viewer` may restore a trashed `record`.
    fn can_restore(&self, _viewer: &Viewer, _record: &Map<String, Value>) -> bool {
        true
    }

    /// Whether `viewer` may delete a trashed `record` for good.
    fn can_force_delete(&self, _viewer: &Viewer, _record: &Map<String, Value>) -> bool {
        true
    }

    /// Change the validated input before a record is created, such as to set `user_id`. Keys
    /// added here are saved too, even without a form field.
    fn mutate_before_create(&self, _data: &mut Map<String, Value>, _viewer: &Viewer) {}

    /// Change the validated input before `record` is updated. Keys added here are saved too.
    fn mutate_before_save(&self, _data: &mut Map<String, Value>, _record: &Map<String, Value>, _viewer: &Viewer) {}

    /// Runs after a record was created, with every column of the new record.
    fn after_create<'a>(&'a self, _record: &'a Map<String, Value>, _viewer: &'a Viewer) -> HookFuture<'a> {
        done()
    }

    /// Runs after a record was updated, with every column of the updated record.
    fn after_save<'a>(&'a self, _record: &'a Map<String, Value>, _viewer: &'a Viewer) -> HookFuture<'a> {
        done()
    }

    /// Runs before a record is deleted, alone or in a bulk delete. An error stops the delete.
    fn before_delete<'a>(&'a self, _record: &'a Map<String, Value>, _viewer: &'a Viewer) -> HookFuture<'a> {
        done()
    }

    /// Runs after a trashed record was restored.
    fn after_restore<'a>(&'a self, _record: &'a Map<String, Value>, _viewer: &'a Viewer) -> HookFuture<'a> {
        done()
    }

    /// Runs after a record was deleted (or trashed), with the columns it had.
    fn after_delete<'a>(&'a self, _record: &'a Map<String, Value>, _viewer: &'a Viewer) -> HookFuture<'a> {
        done()
    }
}
