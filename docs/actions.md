# Actions

Actions run your own async Rust code from the list page or a view page.

| Where | Added with | Runs on |
| --- | --- | --- |
| Each row's menu, and the record's view page | `table.actions([..])` | One record |
| The bulk menu, for the selected rows | `table.bulk_actions([..])` | The selected records |
| The list page's header | `table.header_actions([..])` | Nothing in particular |

```rust
Action::make("publish")
    .icon("check-circle")
    .color("success")
    .requires_confirmation()
    .modal_description("The product will show in the storefront right away.")
    .visible(|record| record.get("status").and_then(|status| status.as_str()) != Some("published"))
    .success_notification("Product published.")
    .action(|context| async move {
        context.query().update(Values::new().set("status", "published")).await?;
        Ok(())
    })
```

## Building an action

| Method | |
| --- | --- |
| `label`, `icon`, `color` | How the button looks; the label defaults to the name as a headline |
| `requires_confirmation()` | Ask before running |
| `modal_heading`, `modal_description`, `modal_submit_label` | The confirmation or form modal's text |
| `form([..])` | Ask for input first, with [form fields](forms.md) and their validation |
| `visible(fn)` | Show a record action only on the records for which it returns `true` |
| `success_notification(text)` | The toast after it ran ("Done." by default) |
| `keep_selection()` | Keep a bulk action's selection after it ran |

## The context

The closure gets an `ActionContext`:

| Method | |
| --- | --- |
| `query()` | A query on the resource's table, limited to the action's records |
| `table()` | A query on the whole table |
| `record()` | The record, for a record action |
| `ids()` | The keys of the records the action runs on |
| `get(name)`, `data()` | The modal form's validated input |
| `viewer()` | Who ran it |

An action with a form:

```rust
Action::make("restock")
    .form([TextInput::make("quantity").numeric().required().min_value(1.0)])
    .action(|context| async move {
        let current = context.record().and_then(|record| record.get("stock")?.as_i64()).unwrap_or(0);
        let added = context.get("quantity").and_then(|value| value.as_i64()).unwrap_or(0);
        context.query().update(Values::new().set("stock", current + added)).await?;
        Ok(())
    })
```

An error from the closure fails the request, as an error from any handler does.

## Steps

An action's form can be a [wizard](forms.md#wizards), so its modal asks in steps. Each step is
checked before the next shows, and the submit button shows on the last:

```rust
Action::make("quick_add")
    .modal_submit_label("Add product")
    .form([Wizard::make().steps([
        Step::make("Product").schema([
            TextInput::make("name").required(),
            TextInput::make("sku").label("SKU").required().unique(),
        ]),
        Step::make("Stock").columns(2).schema([
            TextInput::make("price").numeric().required().min_value(0.0),
            TextInput::make("stock").numeric().required().default(0),
        ]),
    ])])
    .action(|context| async move {
        // context.get("name"), context.get("price"), …
        Ok(())
    })
```
