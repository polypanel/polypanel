# Actions

Actions run your own async Rust code from the list page or a view page.

| Where | Added with | Runs on |
| --- | --- | --- |
| Each row's menu, and the record's view page | `table.actions([..])`, `table.action_group(..)` | One record |
| The bulk bar, for the selected rows | `table.bulk_actions([..])`, `table.bulk_action_group(..)` | The selected records |
| The list page's header | `table.header_actions([..])`, `table.header_action_group(..)` | Nothing in particular |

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
| `key_bindings([..])` | [Keyboard shortcuts](#keyboard-shortcuts) that run it |
| `button()`, `link()`, `icon_button()` | [How it shows](#how-actions-show), and for a record action, in its row |
| `slide_over()`, `modal_width(width)` | [Where its modal opens](#modals-and-slide-overs), and how wide it is |

## How actions show

Header actions and the view page's actions are buttons. A record action goes in its row's ⋮ menu,
unless you give it a style, which puts it in the row next to View, Edit, and Delete:

| Method | Looks like |
| --- | --- |
| `button()` | A solid button in its color |
| `link()` | Its icon and label in its color |
| `icon_button()` | Its icon alone; the label is the tooltip, and what screen readers say |

```rust
Action::make("publish").icon("check-circle").color("success").icon_button()
```

### Action groups

`ActionGroup` puts actions behind one menu button, to keep a header, a bulk bar, or a row short:

```rust
Table::make()
    .header_actions([Action::make("quick_add")])
    .header_action_group(
        ActionGroup::make([Action::make("archive_drafts"), Action::make("recount")])
            .label("Tools")
            .icon("cog-6-tooth"),
    )
    .bulk_action_group(
        ActionGroup::make([Action::make("feature"), Action::make("unfeature")]).label("Featured"),
    )
    .action_group(ActionGroup::make([Action::make("archive"), Action::make("restore")]).label("Status"))
```

| Method | |
| --- | --- |
| `label(text)` | The button's text in a header or bulk bar, and its tooltip in a row ("More actions" by default) |
| `icon(name)` | The button's icon (`ellipsis-vertical` by default) |
| `color(color)` | The button's color (`gray` by default) |
| `button()` | Show a row's group with its label, like a header's |

`action_group`, `bulk_action_group`, and `header_action_group` each add one group, after the
list's other actions; add as many as you need. The menu opens with a click or Enter, its items
move with the arrow keys, Home, and End, and Escape closes it. Actions in a group run, and are
tested, by name like any other.

### Select actions

`Action::select(name, options)` shows a header action as a select: choosing an option runs the
action, and the closure reads the option with `context.get("value")`. Only the given values are
accepted. In an action group it asks for the option in a modal instead.

```rust
Action::select("feature_status", [("draft", "Draft"), ("published", "Published")])
    .label("Feature all…")
    .action(|context| async move {
        let status = context.get("value").and_then(|value| value.as_str()).unwrap_or_default().to_owned();
        context.table().filter(col("status").eq(status)).update(Values::new().set("is_featured", true)).await?;
        Ok(())
    })
```

### Modals and slide-overs

An action with a confirmation or a form opens a modal in the middle of the screen. `slide_over()`
opens it in a panel at the side instead: the right in a left-to-right language, and the left in
Arabic. `modal_width` sets either's width, as `sm`, `md`, `lg` (a modal's default), `xl`, `2xl` up
to `7xl`, or `screen`; a slide-over is `md` unless you set it.

```rust
Action::make("restock").slide_over().form([..])
Action::make("quick_add").modal_width("2xl").form([..])
```

## Replicating a record

`Action::replicate()` is a ready-made record action that copies a record into a new one and opens
the copy's edit form (or its edit modal, for a [simple resource](resources.md#simple-resources)).
It shows only to users who may create records.

```rust
.actions([Action::replicate()
    .form([
        TextInput::make("name").label("New name").required(),
        TextInput::make("sku").label("New SKU").required().unique(),
    ])
    .excluding(["published_at", "url_handle"])
    .mutate_replica(|replica, _original| {
        replica.insert("status".into(), "draft".into());
    })])
```

The copy takes every column but the primary key, with fresh timestamps, and at the end of a
[reorderable](tables.md#reordering) table. It gets:

- **Its own files.** Each uploaded file is copied under a new name, so deleting or replacing one
  record's file leaves the other's in place.
- **The original's relations.** Many-to-many choices and [has one](forms.md#has-one) records
  are copied too, when the form has fields for them.
- **The form's values.** Fields of the action's form replace the copied columns: ask for anything
  unique, such as a SKU or a slug. The form starts with the original's values, so the user changes
  only what must differ, and `unique()` checks against the resource's table.

`excluding([..])` leaves columns out, so they get their database default, and also fields of has
one layouts and many-to-many selects, such as a has one record's unique column.
`mutate_replica(|replica, original| ..)` changes the copy before it's saved. The resource's
`mutate_before_create` and `after_create` hooks don't run.

The usual methods still apply: `label("Duplicate")`, `modal_heading`, `success_notification`, and
so on.

## Keyboard shortcuts

`key_bindings([..])` runs a header action, or an action on the view page, from the keyboard:

```rust
Action::make("quick_add").key_bindings(["mod+shift+a"])
```

`mod` is ⌘ on a Mac and Ctrl elsewhere; `ctrl`, `meta`, `alt`, and `shift` combine with one key,
such as `mod+k`, `alt+n`, or `shift+?`. The button's tooltip shows the shortcut. Shortcuts follow
the key's position, so they work on other keyboard layouts too, such as Arabic. A shortcut without
Ctrl, ⌘, or Alt waits until the user isn't typing in a field.

PolyPanel's own shortcuts:

| Keys | |
| --- | --- |
| Ctrl/⌘+S | Save the form in front: the create or edit page, or a modal's form |
| Escape | Close the modal on top |
| `/` or Ctrl/⌘+K | Search everything |

A shortcut reaches only the modal on top, or the page when no modal is open. Custom pages can use
the same helpers: `useKeys(['mod+s'], save)` from `@polypanel/react`.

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

An action's form takes any field, file uploads and [live fields](forms.md#live-fields) included.
An upload stores the file as soon as it's chosen, and the action gets its path:

```rust
Action::make("attach_file")
    .form([
        // Picking a box size fills in the quantity, before the action runs.
        Select::make("box")
            .options([("12", "Box of 12"), ("24", "Box of 24")])
            .live()
            .after_state_updated(|state| {
                if let Some(size) = state.text("box").and_then(|size| size.parse::<i64>().ok()) {
                    state.set("quantity", size);
                }
            }),
        TextInput::make("quantity").numeric(),
        FileUpload::make("file").directory("product-files").accepted_file_types([".pdf"]),
    ])
    .action(|context| async move {
        let path = context.get("file").and_then(|file| file.as_str());
        // Save `path` with the record.
        Ok(())
    })
```

The modal's selects list their own `options`; selects that search the server (`remote()`) and
`create_option_form` work in resource forms only.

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
