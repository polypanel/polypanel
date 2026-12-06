# Testing your resources

`polypanel::testing` tests your resources the way a browser uses them: it opens their pages, fills
their forms, and runs their actions over HTTP, so policies, validation, hooks, and tenancy all
apply. Use it in Laravel for Rust's own tests, with `#[laravel::test]`:

```rust
use laravel::testing::prelude::*;
use polypanel::testing::ResourceTest;

#[laravel::test]
async fn products_can_be_listed_and_created(app: Application) {
    let admin = create!(User::factory() { email: "admin@example.com" }).await.unwrap();
    let products = ResourceTest::new(&app, "products").acting_as(&admin);

    products
        .search("keyboard")
        .list()
        .await
        .assert_can_see("name", ["Mechanical Keyboard"])
        .assert_cannot_see("name", ["Gaming Mouse"]);

    products.create(json!({})).await.assert_errors(["name", "sku"]);
    products
        .create(json!({ "name": "Desk Mat", "sku": "DM-001", "price": 19, "stock": 3, "status": "draft" }))
        .await
        .assert_saved();
}
```

The demo's `demo/tests/resource_testing.rs` uses every helper.

## Choosing the resource

| Method | What it does |
| --- | --- |
| `ResourceTest::new(&app, "products")` | The resource with that slug, in the first panel |
| `.panel("support")` | In the panel with this id instead |
| `.tenant("cairo")` | In this tenant, for a [tenant panel](tenancy.md) |
| `.acting_as(&user)` | Send every request as this user; without it, as a guest |

## The list

`.search(term)`, `.filter(name, value)`, `.sort(column)`, `.sort_desc(column)`, and
`.per_page(rows)` return a copy with that query, and `.list()` opens the list page:

| Assertion | Checks |
| --- | --- |
| `assert_can_see(column, values)` | Records whose `column` holds each value are on the page |
| `assert_cannot_see(column, values)` | No record on the page has any of the values |
| `assert_order(column, values)` | The page's records, in this order |
| `assert_count(n)` | How many records match, across every page |
| `assert_column_exists(name)`, `assert_column_missing(name)` | The table's columns |
| `assert_filter_exists(name)` | The table's filters |
| `assert_action_exists(name)`, `assert_action_missing(name)` | Its record actions |
| `assert_bulk_action_exists(name)`, `assert_header_action_exists(name)` | Its bulk and header actions |
| `assert_action_hidden_for(action, column, value)` | The action is hidden on that record |

`records()` answers the page's records, for checks of your own.

## Forms and record pages

`.create_page()` and `.edit_page(key)` open a form page:

| Assertion | Checks |
| --- | --- |
| `assert_field_exists(name)`, `assert_field_missing(name)` | The field, inside any section, tab, or step |
| `assert_field_required(name)` | The field is required |
| `assert_value(name, value)` | The value the field starts with: the record's, or its default |

`.view(key)` opens a record's view page, with `assert_sees(name, value)`,
`assert_action_exists(name)`, and `record()`.

## Saving and actions

These submit what the browser would, and answer what the panel did:

- `.create(data)`, `.edit(key, data)`, and `.delete(key)`;
- `.record_action(name, key, data)`, `.bulk_action(name, keys, data)`, and
  `.header_action(name, data)`, with the action's form values as `data`.

Assert on the answer with `assert_saved()` (it worked), `assert_errors(["field"])` (validation
failed on those fields), `assert_forbidden()`, `assert_not_found()`, or `assert_redirect_to(url)`.

Every page and answer also has `response()`, Laravel for Rust's `TestResponse`, for anything
else, such as `response().assert_redirect_to("/admin/login")` for a guest.

## Multi-factor authentication

In a panel with [multi-factor authentication](panels.md#multi-factor-authentication),
`polypanel::mfa::current_code(&secret)` is the code an authenticator app would show, to log in through
the challenge in a test.
