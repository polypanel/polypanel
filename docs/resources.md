# Resources

A resource is one database table, managed through a list page, a create page, an edit page and a
view page. Implement `Resource` with the table, the form, and the table columns; every other
method has a default.

```rust
use polypanel::prelude::*;

pub struct ProductResource;

impl Resource for ProductResource {
    fn model_table(&self) -> &str {
        "products"
    }

    fn form(&self, form: Form) -> Form {
        form.schema([TextInput::make("name").required()])
    }

    fn table(&self, table: Table) -> Table {
        table.columns([TextColumn::make("name").searchable().sortable()])
    }
}
```

Register it with `Panel::make().resource(ProductResource)`, or generate one with
`make:polypanel-resource` (see [Getting started](getting-started.md)).

## Names and navigation

| Method | Default | |
| --- | --- | --- |
| `slug` | the table, as `order-items` | The URL segment: `/admin/order-items` |
| `model_label` | `Order Item` | The singular label, in buttons and titles |
| `plural_model_label` | `Order Items` | The list page's title and the navigation label |
| `record_title_attribute` | none | A column that names a record, as in "Edit Keyboard" |
| `primary_key` | `id` | |
| `timestamps` | `true` | Fill `created_at` and `updated_at` on writes |
| `navigation_icon` | `rectangle-stack` | A Heroicons outline name |
| `navigation_group` | none | The sidebar group |
| `navigation_sort` | `0` | The order in the sidebar |
| `navigation_badge` | none | A short text next to the link; see below |
| `navigation_badge_color` | `primary` | `primary`, `gray`, `success`, `warning`, `danger`, or `info` |
| `navigation_badge_tooltip` | none | Shown when the badge is hovered; translated like labels |

### Navigation badges

`navigation_badge` runs on every page load and returns the text of a badge, or `None` for none.
`polypanel::resource::query(self)` is a query on the resource's table that keeps to the current
tenant's records and leaves out trashed ones:

```rust
use laravel::db::col;

fn navigation_badge<'a>(&'a self, _viewer: &'a Viewer) -> BadgeFuture<'a> {
    Box::pin(async move {
        let drafts = polypanel::resource::query(self).filter(col("status").eq("draft")).count().await?;
        Ok((drafts > 0).then(|| drafts.to_string()))
    })
}

fn navigation_badge_color(&self) -> &str {
    "warning"
}
```

Keep it to one quick query: it runs for every resource the user can see, on every page. Custom
pages have `navigation_badge` and `navigation_badge_color` too.

## Simple resources

A small table, such as coupons or tags, doesn't need pages of its own. Return `true` from
`simple` and the list page does everything: New opens the create form in a modal, and Edit (or a
click on a row that has no view page) opens the edit form in one.

```rust
impl Resource for CouponResource {
    fn simple(&self) -> bool {
        true
    }
    // ...
}
```

- Saving closes the modal and keeps the list as it was: its search, filters, sort, and page.
  Validation errors show in the modal.
- The create and edit URLs still work, from global search or a bookmark: `/admin/coupons/create`
  goes to `/admin/coupons?create=1`, and `/admin/coupons/3/edit` to `/admin/coupons?edit=3`,
  which open the modal and then drop the parameter from the address.
- The view page stays, unless `can_view` returns `false`. Relation managers show on the view page
  only, since the edit form is a modal.
- Policies and lifecycle hooks work as on any resource.

`make:polypanel-resource Coupon --simple` writes a simple resource.

## Relationships

`relations` lists the `belongs to` relationships that columns and entries may read through with a
dotted name:

```rust
fn relations(&self) -> Vec<BelongsTo> {
    // Joins `categories` on `category_id = categories.id`.
    vec![BelongsTo::make("category", "categories")]
}

fn table(&self, table: Table) -> Table {
    table.columns([TextColumn::make("category.name").label("Category").sortable()])
}
```

Use `.foreign_key("parent_id")` and `.owner_key("uuid")` when the columns aren't the defaults. A
form field picks the related record with
`Select::make("category_id").relationship("categories", "name")`.

## Relation managers

A relation manager lists an owner record's related records (a has-many relationship, or
[many-to-many](#many-to-many)) below its edit form, with search, filters, sorting, and pages, and a
modal form to create, edit, and delete them. Implement `RelationManager` and return it from `relation_managers`:

```rust
use std::sync::Arc;

use polypanel::prelude::*;

pub struct ProductsRelationManager;

impl RelationManager for ProductsRelationManager {
    fn relationship(&self) -> &str {
        "products"
    }

    fn related_table(&self) -> &str {
        "products"
    }

    /// The column of `products` that holds the category's key.
    fn foreign_key(&self) -> &str {
        "category_id"
    }

    fn form(&self, form: Form) -> Form {
        form.columns(2).schema([
            TextInput::make("name").required(),
            TextInput::make("sku").label("SKU").required().unique(),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table.columns([
            TextColumn::make("name").searchable().sortable(),
            TextColumn::make("sku").label("SKU"),
        ])
    }
}

impl Resource for CategoryResource {
    // ...

    fn relation_managers(&self) -> Vec<Arc<dyn RelationManager>> {
        vec![Arc::new(ProductsRelationManager)]
    }
}
```

Leave the foreign key out of the form: PolyPanel sets it to the owner's key on create, and a related
record is only reachable through its own owner. The title ("Products") and the record label
("Product") come from `relationship`; override `title` and `model_label` to change them. A
resource with more than one relation manager shows them as tabs.

The table and form work as on a resource, with validation, `unique` rules, conditional and
dependent fields, and related columns through `relations`. Table actions, bulk deletion, export,
and reordering stay on resource pages. Override `primary_key`, `timestamps` (default `true`), or
`soft_deletes` (default `false`) to match the related table.

Who may change related records:

- the owner's own `can_edit` decides whether the table is editable at all. On the view page the
  table is always read-only.
- `can_create(viewer, owner)`, `can_edit(viewer, owner, record)`, and
  `can_delete(viewer, owner, record)` decide per owner and per related record. They allow
  everything by default.

The table loads from `GET /{panel}/{resource}/{record}/relations/{relationship}` as JSON, with the
list page's `search`, `sort`, `direction`, `per_page`, `page`, and `filters[...]` parameters, so
the owner's unsaved edits stay in place while the table changes.

### Many-to-many

A relation manager over a pivot table lists the records linked to the owner, and attaches and
detaches them. Return the pivot table from `pivot_table`; `foreign_key` is then the pivot's column
that holds the owner's key:

```rust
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

    /// The pivot's column that holds the collection's key.
    fn foreign_key(&self) -> &str {
        "collection_id"
    }

    // form and table as above
}
```

An "Attach" button opens a modal that searches the records not linked yet by
`record_title_attribute` (default `name`), and links the chosen ones. Each row has a "Detach"
button that removes the link and keeps the record. Creating a record from the manager links it
too, and deleting one deletes its links.

The pivot's column for the related record's key is `related_pivot_key`, by default the related
table's singular name and `_id` (`product_id`). `can_attach(viewer, owner)` and
`can_detach(viewer, owner, record)` decide who may change the links; they allow everything by
default.

### Associating and dissociating

A has-many relation manager can also take existing records that belong to no owner, and give them
back. Return `true` from `associates`:

```rust
impl RelationManager for ProductsRelationManager {
    fn associates(&self) -> bool {
        true
    }

    /// Published products stay in their category.
    fn can_dissociate(&self, _viewer: &Viewer, _owner: &Map<String, Value>, record: &Map<String, Value>) -> bool {
        record.get("status").and_then(Value::as_str) != Some("published")
    }

    // relationship, related_table, foreign_key, form, and table as above
}
```

An "Associate" button opens a modal that searches the related records whose foreign key is `NULL`,
by `record_title_attribute`, and points the chosen ones at the owner. Each row has a "Dissociate"
button that sets its foreign key back to `NULL` and keeps the record, and rows can be selected to
dissociate several at once. The foreign key column has to be nullable. `can_associate(viewer,
owner)` and `can_dissociate(viewer, owner, record)` decide who may do it; they allow everything by
default, and both need the viewer to be allowed to edit the owner. The endpoints are `POST
.../relations/{relationship}/associate` and `.../dissociate`, with `records`, a list of keys.

### Relation groups

Relation managers can share one tab: return `RelationGroup`s from `relation_groups`, each with a
label and the managers' `relationship` names. The group's managers show one above the other in its
tab; managers in no group keep a tab of their own.

```rust
fn relation_groups(&self) -> Vec<RelationGroup> {
    vec![RelationGroup::make("Contact book", ["addresses", "notes"]).icon("users")]
}
```

## Clusters

A cluster puts resources and custom pages under one navigation item, with a sub-navigation of
their own beside the page and their URLs under the cluster's: categories and collections in a
catalog cluster are at `/admin/catalog/categories` and `/admin/catalog/collections`. Add the
cluster to the panel, then return its slug from each member's `cluster`:

```rust
Panel::make()
    .cluster(Cluster::make("catalog").icon("squares-2x2").navigation_group("Shop"))
    .resource(CategoryResource)
    .resource(CollectionResource)
```

```rust
impl Resource for CategoryResource {
    fn cluster(&self) -> Option<&str> {
        Some("catalog")
    }
    // ...
}
```

`/admin/catalog` opens the first member the user may open. The members are listed in the
sub-navigation by their `navigation_sort`, and the cluster's navigation item takes the cluster's
`label` (by default its slug's headline, "Catalog"), `icon`, `navigation_group`, and
`navigation_sort`. A custom page joins a cluster the same way, with `CustomPage::cluster`. The
panel panics when it's built if a resource or page names a cluster it doesn't have.

## Record sub-navigation

`record_sub_navigation` lists the links beside a record's pages: its view and edit pages, a page
of its related records, and the records of a [nested resource](#nested-resources). Links the user
may not open are left out.

```rust
fn record_sub_navigation(&self) -> Vec<RecordPage> {
    vec![
        RecordPage::view(),
        RecordPage::edit(),
        RecordPage::related("notes").icon("chat-bubble-left-right"),
        RecordPage::nested("addresses"),
    ]
}
```

Each link takes `label` and `icon` to change its own. On wide screens the links are a column at the
start of the page; on small ones, a row above it.

### Pages of related records

`RecordPage::related("notes")` links to `/{panel}/{resource}/{record}/related/notes`, a page with
only the `notes` relation manager, the `ManageRelatedRecords` page. It needs the viewer to be
allowed to view the record, and changing the related records needs permission to edit it, as on
the record's own pages. The relation manager still shows on the view and edit pages as well.

## Nested resources

A nested resource's records belong to a parent record and are served under it: a customer's
addresses at `/admin/customers/{customer}/addresses`, `/admin/customers/{customer}/addresses/create`,
and `/admin/customers/{customer}/addresses/{address}/edit`. Return the parent resource's slug and
the column that holds its key from `parent`:

```rust
pub struct AddressResource;

impl Resource for AddressResource {
    fn model_table(&self) -> &str {
        "addresses"
    }

    fn parent(&self) -> Option<ParentResource> {
        Some(ParentResource::make("customers", "customer_id"))
    }

    // form and table, without the customer_id field
}
```

Register it on the panel like any resource. Under a parent record:

- every query only sees the parent's records: the list, record pages, saves, deletes, actions,
  exports, and options;
- new records get the parent's key, whatever the form sent;
- the parent record has to exist (else `404`), and the user has to be allowed to view it with the
  parent's `can_view` (else `403`), before the nested resource's own policies apply;
- breadcrumbs start with the parent resource and record, and the parent's record sub-navigation
  stays beside the page, with the nested resource marked.

A nested resource has no URL of its own, so it's left out of the navigation and global search:
link to it with `RecordPage::nested` from the parent's record sub-navigation. Its parent can't be
nested itself.

## Authorization

Each check gets the `Viewer`: the signed-in user, if the panel knows your user type (see
[Panels](panels.md#login-and-users)). Record checks also get the record.

```rust
fn can_create(&self, viewer: &Viewer) -> bool {
    viewer.user::<User>().is_some_and(|user| user.is_admin)
}

fn can_delete(&self, _viewer: &Viewer, record: &Map<String, Value>) -> bool {
    record.get("is_active").and_then(Value::as_bool) != Some(true)
}
```

| Method | Guards |
| --- | --- |
| `can_view_any` | The list page, and the resource in the navigation and global search |
| `can_create` | The create page |
| `can_view` | A record's view page |
| `can_edit` | A record's edit page |
| `can_delete` | Deleting a record, alone or in a bulk delete |
| `can_restore`, `can_force_delete` | Restoring and permanently deleting trashed records |
| `can_reorder` | Dragging rows of a [reorderable](tables.md#reordering) table |

Every check allows by default. Buttons the viewer may not use are hidden, the routes answer 403,
and bulk deletes skip the records the viewer may not delete.

## Lifecycle hooks

`mutate_before_create` and `mutate_before_save` change the validated input before it is saved.
Keys they add are saved too, even without a form field:

```rust
fn mutate_before_create(&self, data: &mut Map<String, Value>, viewer: &Viewer) {
    if let Some(user) = viewer.user::<User>() {
        data.insert("user_id".into(), user.id.into());
    }
}
```

`after_create`, `after_save`, `before_delete`, `after_delete` and `after_restore` run async code
with the record. An error from `before_delete` stops the delete.

```rust
fn after_create<'a>(&'a self, record: &'a Map<String, Value>, _viewer: &'a Viewer) -> HookFuture<'a> {
    Box::pin(async move {
        // Mark the product's category as having products (`laravel::db::{self, Values, col}`).
        if let Some(category) = record.get("category_id").and_then(Value::as_i64) {
            db::table("categories")
                .filter(col("id").eq(category))
                .update(Values::new().set("has_products", true))
                .await?;
        }
        Ok(())
    })
}
```

With the panel's [`database_transactions`](panels.md#saving-safely), the save and its hooks run in
one transaction: an error from `after_create` or `after_save`, such as an `InvalidInput` for a rule
that needs the saved record, undoes the save and shows on the form. Override
`database_transactions` to decide for one resource:

```rust
fn database_transactions(&self) -> Option<bool> {
    Some(true) // or Some(false); None follows the panel
}
```

The demo's coupons allow only one active coupon of 50% or more, checked in `after_save`.

## Soft deletes

Give the table a nullable `deleted_at` column and return `true` from `soft_deletes`. Deleting
then moves records to the trash. The list hides trashed records until its "Trashed" filter asks
for them, and they can be restored or deleted for good, one by one or in bulk. Trashed records can
be viewed but not edited.

## Global search

The search box in the top bar (focus it with `/` or Ctrl+K) searches every resource the viewer can
list:

```rust
fn globally_searchable_attributes(&self) -> Vec<&str> {
    vec!["name", "sku", "category.name"]
}

fn global_search_details(&self) -> Vec<(&str, &str)> {
    vec![("Category", "category.name")]
}
```

It searches the record title attribute by default; return an empty list to leave a resource out.
`global_search_limit` (5 by default) caps the results per resource. A result opens the record's
view page, or its edit page when it has no view page.
