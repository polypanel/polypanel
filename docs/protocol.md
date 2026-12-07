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

## 4. Complete Reference Sample (Supplier Evaluation Module)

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
