# Resources

A resource is one database table, managed through a list page, a create page, an edit page and a
view page. Implement `Resource` with the table, the form, and the table columns; every other
method has a default.

```rust
use tram::prelude::*;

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
`make:tram-resource` (see [Getting started](getting-started.md)).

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
