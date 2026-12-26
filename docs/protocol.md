# PolyPanel Canonical JSON Protocol (`v1`)

PolyPanel separates **backend definition** (`backends/laravel-php`, `backends/laravel-rust`, and
future `backends/laravel-go`) from **frontend rendering** (`@polypanel/react` and future
`@polypanel/vue`) through a single declarative JSON contract delivered over
[Inertia.js](https://inertiajs.com) and stored in `polypanel_schemas` by `SchemaEngine`.

---

## 1. Envelope (Stored in `polypanel_schemas`)

Every compiled or runtime-registered schema is stored with explicit metadata:

| Field | Type | Description |
| --- | --- | --- |
| `schema_key` | `string` | Unique identifier, e.g. `admin.products` or `ops.supplier_eval` |
| `schema_version` | `integer` | Monotonically increasing version (`1`, `2`, ...) |
| `schema_hash` | `string` | 64-char `SHA-256` hex digest of `schema_json` for deduplication |
| `source` | `'code' \| 'builder' \| 'ai'` | Origin of the schema (`code` compiles never overwrite `builder` or `ai` without `--force`) |
| `status` | `'draft' \| 'published' \| 'archived'` | Lifecycle state |
| `schema_json` | `object` | Canonical declarative schema payload |

---

## 2. Canonical Schema Structure (`schema_json`)

```json
{
    "panel": "admin",
    "resource": {
        "slug": "supplier-evaluations",
        "label": "Supplier Evaluation",
        "pluralLabel": "Supplier Evaluations",
        "table": "supplier_evaluations",
        "primaryKey": "id",
        "navigationIcon": "clipboard-document-check",
        "navigationGroup": "Operations",
        "recordTitleAttribute": "supplier_name",
        "softDeletes": true,
        "simple": false
    },
    "form": {
        "columns": 2,
        "fields": []
    },
    "table": {
        "columns": [],
        "filters": [],
        "searchable": true,
        "perPageOptions": [10, 25, 50],
        "bulkDelete": true,
        "striped": false,
        "exportable": false,
        "reorderColumn": null,
        "actions": [],
        "bulkActions": [],
        "headerActions": []
    },
    "infolist": {
        "columns": 2,
        "fields": []
    }
}
```

### Allowed Declarative Field Kinds (`form.fields[].kind`)

- **Inputs:** `text`, `email`, `password`, `number`, `textarea`, `select`, `toggle`, `checkbox`,
  `radio`, `checkbox_list`, `date`, `date_time`, `time`, `tags_input`, `key_value`, `color_picker`,
  `markdown_editor`, `rich_editor`, `repeater`, `builder`, `file_upload`, `slider`,
  `toggle_buttons`, `code_editor`, `one_time_code`, `morph_to_select`, `hidden`, `placeholder`,
  `custom`.
- **Layouts:** `section`, `grid`, `flex`, `fieldset`, `tabs`, `tab`, `wizard`, `step`.
- **Infolist & Decorations:** `entry`, `callout`, `text_block`, `html`, `image`, `empty_state`,
  `relation_table`.

### Field Permissions (`form.fields[].permissions`)

Any field, and any layout in code-defined resources, can limit who sees and who changes it:

```json
{ "name": "salary", "kind": "number", "permissions": { "view": ["admin", "hr"], "edit": ["admin"] } }
```

- A missing `view` or `edit` list allows everyone; an empty list allows no one. Whoever can't view a
  field can't edit it either.
- The viewer's roles come from the panel: `resolveRolesUsing()` in PHP, `resolve_roles()` in Rust.
- The backend enforces them. A hidden field is left out of forms, tables, infolists, records, and
  revisions, and a list can't be searched, sorted, or filtered by it. A field the viewer can't edit
  is sent with `readOnly: true`, and any submitted value for it is ignored: updates keep the stored
  value, and new records get the field's `default`.
- Table columns, filters, and infolist entries follow the form field with the same name (a filter's
  `column`, when it has one).

### Allowed Column Formats (`table.columns[].format.type`)

`text`, `boolean`, `badge`, `date`, `date_time`, `money`, `number`, `image`, `custom`, `toggle`,
`checkbox`, `color`, `select`, `text_input`.

---

## 3. Security Invariants (Enforced by `SchemaLinter`)

1. **Strictly Declarative:** Schemas must never contain executable code strings (`<script`,
   `javascript:`, `eval(`, `function(`).
2. **Unique Leaf Paths:** Every input field within a form must have a non-empty, unique `name`.
3. **Valid Visibility Targets:** Any `visibleWhen.field` must reference an existing field name in
   the same form.
4. **Server-Side Authority:** Backends always validate submissions against the stored `schema_json`
   identified by `schema_key` + `schema_version` — never against client-supplied schema payloads.

---

## 4. Tenancy & Revisions

**Multi-tenancy.** In a single-database tenant panel, `polypanel_schemas`, `dynamic_records`, and
`dynamic_record_revisions` rows carry the tenant's key in `tenant_id`, and each tenant only reads and
writes its own.

- Schemas with `source: "code"` and no `tenant_id`, as `polypanel:compile` saves them, are shared:
  a tenant reads them until it saves its own version of the key, which continues their version
  numbers. A tenant can't delete a shared schema.
- Select relations with `"target": "table"` only offer the tenant's rows when the table has the
  tenancy's ownership column (`team_id`, for example). Other tables are shared by every tenant.
- In multi-database mode each tenant's database has its own copy of these tables.

**Revisions.** Every change to a dynamic record appends a row to `dynamic_record_revisions` with the
`schema_version` it was made under. Restoring a revision runs the schema's `upcast` rules from that
version first, so renamed fields keep their values, and leaves fields the viewer can't edit as they
are.

---

## 5. Complete Reference Sample (Supplier Evaluation Module)

```json
{
    "schema_key": "ops.supplier_eval",
    "panel": "admin",
    "resource": {
        "slug": "supplier-evaluations",
        "label": "Supplier Evaluation",
        "pluralLabel": "Supplier Evaluations",
        "primaryKey": "id",
        "navigationIcon": "clipboard-document-check",
        "navigationGroup": "Operations",
        "softDeletes": true
    },
    "form": {
        "columns": 2,
        "fields": [
            {
                "name": "details",
                "kind": "section",
                "label": "Evaluation Details",
                "columns": 2,
                "columnSpan": 12,
                "required": false,
                "disabled": false,
                "numericOptions": false,
                "collapsible": false,
                "collapsed": false,
                "inline": false,
                "schema": [
                    {
                        "name": "supplier_name",
                        "kind": "text",
                        "label": "Supplier Name",
                        "required": true,
                        "maxLength": 255,
                        "columnSpan": 1,
                        "disabled": false,
                        "numericOptions": false,
                        "collapsible": false,
                        "collapsed": false,
                        "inline": false
                    },
                    {
                        "name": "batch_code",
                        "kind": "text",
                        "label": "Batch Code",
                        "required": true,
                        "columnSpan": 1,
                        "disabled": false,
                        "numericOptions": false,
                        "collapsible": false,
                        "collapsed": false,
                        "inline": false
                    },
                    {
                        "name": "quality_score",
                        "kind": "number",
                        "label": "Quality Score",
                        "required": true,
                        "min": 0,
                        "max": 100,
                        "columnSpan": 1,
                        "disabled": false,
                        "numericOptions": false,
                        "collapsible": false,
                        "collapsed": false,
                        "inline": false
                    },
                    {
                        "name": "status",
                        "kind": "select",
                        "label": "Status",
                        "required": true,
                        "options": [
                            { "value": "pending", "label": "Pending" },
                            { "value": "approved", "label": "Approved" },
                            { "value": "rejected", "label": "Rejected" }
                        ],
                        "columnSpan": 1,
                        "disabled": false,
                        "numericOptions": false,
                        "collapsible": false,
                        "collapsed": false,
                        "inline": false
                    },
                    {
                        "name": "rejection_reason",
                        "kind": "textarea",
                        "label": "Rejection Reason",
                        "required": false,
                        "visibleWhen": {
                            "field": "status",
                            "values": ["rejected"],
                            "filled": false,
                            "negate": false
                        },
                        "columnSpan": 12,
                        "disabled": false,
                        "numericOptions": false,
                        "collapsible": false,
                        "collapsed": false,
                        "inline": false
                    }
                ]
            }
        ]
    },
    "table": {
        "columns": [
            {
                "name": "supplier_name",
                "label": "Supplier Name",
                "sortable": true,
                "searchable": true,
                "format": { "type": "text" },
                "toggleable": false
            },
            {
                "name": "quality_score",
                "label": "Quality Score",
                "sortable": true,
                "searchable": false,
                "format": { "type": "number", "decimals": 0 },
                "toggleable": false
            },
            {
                "name": "status",
                "label": "Status",
                "sortable": true,
                "searchable": false,
                "format": {
                    "type": "badge",
                    "colors": [
                        ["pending", "warning"],
                        ["approved", "success"],
                        ["rejected", "danger"]
                    ]
                },
                "toggleable": false
            }
        ],
        "filters": [
            {
                "name": "status",
                "column": "status",
                "label": "Status",
                "type": "select",
                "options": [
                    { "value": "pending", "label": "Pending" },
                    { "value": "approved", "label": "Approved" },
                    { "value": "rejected", "label": "Rejected" }
                ]
            }
        ],
        "searchable": true,
        "perPageOptions": [10, 25, 50],
        "bulkDelete": true,
        "striped": false,
        "exportable": false,
        "reorderColumn": null,
        "actions": [],
        "bulkActions": [],
        "headerActions": []
    }
}
```
