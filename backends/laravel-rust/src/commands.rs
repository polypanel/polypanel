//! Console commands: `polypanel:install`, `make:polypanel-resource`, `make:polypanel-page`, `make:polypanel-plugin`,
//! and
//! `polypanel:notifications-table`, `polypanel:imports-table`, `polypanel:exports-table`, and `polypanel:mfa-table`.
//!
//! [`PolyPanelServiceProvider`](crate::PolyPanelServiceProvider) registers them. The generators write plain
//! source files under the application's base path and never overwrite a file unless `--force` is
//! given.

use std::fs;
use std::path::Path;

use laravel::console::{Commands, Console, clap};
use laravel::str::Str;
use laravel::{Error, ErrorContext as _, Result};

/// The pages PolyPanel renders, which `polypanel:install` re-exports from `@polypanel/react`.
const PAGES: [&str; 14] = [
    "Dashboard",
    "ListRecords",
    "CreateRecord",
    "EditRecord",
    "ViewRecord",
    "ManageRelatedRecords",
    "ModuleBuilder",
    "Login",
    "MfaChallenge",
    "Register",
    "RequestPasswordReset",
    "ResetPassword",
    "EmailVerificationPrompt",
    "EditProfile",
];

/// The module `polypanel:install` writes and the generators register resources and pages in.
const ADMIN_MODULE: &str = "src/admin/mod.rs";

/// Register PolyPanel's commands, for an application that adds them without the service provider.
pub fn register(commands: &mut Commands) {
    commands
        .add::<Install>()
        .add::<MakeResource>()
        .add::<MakePage>()
        .add::<MakePlugin>()
        .add::<NotificationsTable>()
        .add::<ImportsTable>()
        .add::<ExportsTable>()
        .add::<MfaTable>()
        .add::<SchemasTable>()
        .add::<DynamicTables>()
        .add::<ReindexDynamic>()
        .add::<CompileSchemas>()
        .add::<ListSchemas>()
        .add::<Eject>();
}

/// Write PolyPanel's Inertia pages and an admin panel module.
#[derive(clap::Parser)]
#[command(name = "polypanel:install")]
struct Install {
    /// Overwrite files that already exist.
    #[arg(long)]
    force: bool,
}

#[laravel::console::command]
impl Install {
    async fn handle(self, console: &mut Console) -> Result<()> {
        let base = laravel::config().app.base_path.clone();
        for page in PAGES {
            let path = format!("resources/js/pages/PolyPanel/{page}.tsx");
            write(&base, &path, &page_stub(page), self.force, console)?;
        }
        write(&base, ADMIN_MODULE, PANEL_STUB, self.force, console)?;

        console.note(
            "Next steps",
            "1. Add `pub mod admin;` to src/lib.rs.\n\
             2. Serve the panel: `providers.add(PolyPanelServiceProvider::new(crate::admin::panel()))`.\n\
             3. Import the theme in your CSS: `@import '@polypanel/react/theme.css';`.\n\
             4. Add a resource: `make:polypanel-resource Product --generate`.",
        );
        Ok(())
    }
}

/// Create a PolyPanel resource, and register it in the admin panel.
#[derive(clap::Parser)]
#[command(name = "make:polypanel-resource")]
struct MakeResource {
    /// The model the resource manages, such as `Product` or `OrderItem`.
    name: String,
    /// The table the resource manages. Defaults to the model's plural, such as `order_items`.
    #[arg(long)]
    table: Option<String>,
    /// Build the form and table from the table's columns in the database.
    #[arg(long)]
    generate: bool,
    /// Manage the records from the list page alone, creating and editing them in modals.
    #[arg(long)]
    simple: bool,
    /// Overwrite the resource if it exists.
    #[arg(long)]
    force: bool,
}

#[laravel::console::command]
impl MakeResource {
    async fn handle(self, console: &mut Console) -> Result<()> {
        let model = identifier(&self.name)?;
        let table = self.table.unwrap_or_else(|| model.snake().plural());
        let columns = if self.generate {
            let columns = laravel::db::default_connection()?
                .schema()
                .columns(table.clone())
                .await?;
            if columns.is_empty() {
                return Err(Error::msg(format!(
                    "the table `{table}` has no columns; run its migration first"
                )));
            }
            Some(
                columns
                    .into_iter()
                    .map(|column| ColumnInfo {
                        name: column.name,
                        type_name: column.type_name,
                        nullable: column.nullable,
                        has_default: column.default.is_some(),
                        auto_increment: column.auto_increment,
                    })
                    .collect::<Vec<_>>(),
            )
        } else {
            None
        };

        let module = table.clone();
        let name = format!("{model}Resource");
        let base = laravel::config().app.base_path.clone();
        let path = format!("src/admin/{module}.rs");
        if write(
            &base,
            &path,
            &resource_stub(&name, &table, columns.as_deref(), self.simple),
            self.force,
            console,
        )? {
            register_in_panel(&base, &module, &name, "resource", console)?;
        }
        Ok(())
    }
}

/// Create a custom PolyPanel page: a Rust page and the React component it renders.
#[derive(clap::Parser)]
#[command(name = "make:polypanel-page")]
struct MakePage {
    /// The page's name, such as `Reports` or `SalesOverview`.
    name: String,
    /// Overwrite the page if it exists.
    #[arg(long)]
    force: bool,
}

#[laravel::console::command]
impl MakePage {
    async fn handle(self, console: &mut Console) -> Result<()> {
        let page = identifier(&self.name)?;
        let module = page.snake();
        let name = format!("{page}Page");
        let base = laravel::config().app.base_path.clone();
        let component = format!("resources/js/pages/Admin/{page}.tsx");
        write(&base, &component, &page_component_stub(&page), self.force, console)?;
        if write(
            &base,
            &format!("src/admin/{module}.rs"),
            &page_stub_rust(&name, &page),
            self.force,
            console,
        )? {
            register_in_panel(&base, &module, &name, "page", console)?;
        }
        Ok(())
    }
}

/// Create a plugin: its Rust half, with a render hook and a route, and its React half; and add
/// it to the admin panel.
#[derive(clap::Parser)]
#[command(name = "make:polypanel-plugin")]
struct MakePlugin {
    /// The plugin's name, such as `Blog` or `StoreTools`.
    name: String,
    /// Overwrite the plugin if it exists.
    #[arg(long)]
    force: bool,
}

#[laravel::console::command]
impl MakePlugin {
    async fn handle(self, console: &mut Console) -> Result<()> {
        let plugin = identifier(self.name.strip_suffix("Plugin").unwrap_or(&self.name))?;
        let module = plugin.snake();
        let id = plugin.kebab();
        let name = format!("{plugin}Plugin");
        let base = laravel::config().app.base_path.clone();
        let component = format!("resources/js/plugins/{id}.tsx");
        write(
            &base,
            &component,
            &plugin_component_stub(&name, &id, &plugin.headline()),
            self.force,
            console,
        )?;
        if write(
            &base,
            &format!("src/admin/{module}.rs"),
            &plugin_stub(&name, &id),
            self.force,
            console,
        )? {
            register_in_panel(&base, &module, &format!("{name}::make()"), "plugin", console)?;
        }
        console.note(
            "Next steps",
            format!(
                "Register its React half in resources/js/app.tsx, before createInertiaApp:\n\n    \
                 import {module} from './plugins/{id}';\n    registerPlugin({module});"
            ),
        );
        Ok(())
    }
}

/// Write a migration for the `notifications` table that database notifications are saved in.
#[derive(clap::Parser)]
#[command(name = "polypanel:notifications-table")]
struct NotificationsTable;

#[laravel::console::command]
impl NotificationsTable {
    async fn handle(self, console: &mut Console) -> Result<()> {
        migration(
            console,
            "notifications",
            crate::notifications::MIGRATION,
            "Run `migrate`, then call `.database_notifications()` on the panel.",
        )
    }
}

/// Write a migration for the `imports` and `failed_import_rows` tables that imports use.
#[derive(clap::Parser)]
#[command(name = "polypanel:imports-table")]
struct ImportsTable;

#[laravel::console::command]
impl ImportsTable {
    async fn handle(self, console: &mut Console) -> Result<()> {
        migration(
            console,
            "imports",
            crate::imports::MIGRATION,
            "Run `migrate`, then give a table an `.importer(..)`.",
        )
    }
}

/// Write a migration that adds the columns multi-factor authentication uses to the `users` table.
#[derive(clap::Parser)]
#[command(name = "polypanel:mfa-table")]
struct MfaTable;

#[laravel::console::command]
impl MfaTable {
    async fn handle(self, console: &mut Console) -> Result<()> {
        named_migration(
            console,
            "add_app_authentication_to_users_table",
            "users",
            crate::mfa::MIGRATION,
            "Run `migrate`, then call `.multi_factor_authentication()` on the panel.",
        )
    }
}

/// Write a migration for the `exports` table that queued exports use.
#[derive(clap::Parser)]
#[command(name = "polypanel:exports-table")]
struct ExportsTable;

#[laravel::console::command]
impl ExportsTable {
    async fn handle(self, console: &mut Console) -> Result<()> {
        migration(
            console,
            "exports",
            crate::exports::MIGRATION,
            "Run `migrate`, then call `.queue_exports_over(rows)` on a table.",
        )
    }
}

/// Write a migration for the `polypanel_schemas` table that compiled schemas are saved in.
#[derive(clap::Parser)]
#[command(name = "polypanel:schemas-table")]
struct SchemasTable;

#[laravel::console::command]
impl SchemasTable {
    async fn handle(self, console: &mut Console) -> Result<()> {
        migration(
            console,
            crate::engine::TABLE,
            crate::engine::MIGRATION,
            "Run `migrate`, then run `polypanel:compile` to store compiled schemas.",
        )
    }
}

/// Write a migration for `dynamic_records` and `dynamic_record_indexes`.
#[derive(clap::Parser)]
#[command(name = "polypanel:dynamic-tables")]
struct DynamicTables;

#[laravel::console::command]
impl DynamicTables {
    async fn handle(self, console: &mut Console) -> Result<()> {
        migration(
            console,
            crate::dynamic::RECORDS_TABLE,
            crate::dynamic::MIGRATION,
            "Run `migrate` to create `dynamic_records` and `dynamic_record_indexes`.",
        )
    }
}

/// Rebuild `dynamic_record_indexes` from `dynamic_records.payload`.
#[derive(clap::Parser)]
#[command(name = "polypanel:reindex")]
struct ReindexDynamic {
    /// Optional schema key to reindex (defaults to all schemas).
    schema_key: Option<String>,
}

#[laravel::console::command]
impl ReindexDynamic {
    async fn handle(self, console: &mut Console) -> Result<()> {
        let driver = std::sync::Arc::new(crate::engine::DatabaseDriver::default());
        let engine = std::sync::Arc::new(crate::engine::SchemaEngine::new(driver));
        let store = crate::dynamic::DynamicRecordStore::new(engine);
        let count = store.reindex(self.schema_key.as_deref()).await?;
        console.note("PolyPanel reindex", format!("Reindexed {count} dynamic record(s)."));
        Ok(())
    }
}

/// Compile all registered panels, resources, and `schemas/*.json` files into `polypanel_schemas`.
#[derive(clap::Parser)]
#[command(name = "polypanel:compile")]
struct CompileSchemas {
    /// Overwrite AI or builder-managed schemas.
    #[arg(long)]
    force: bool,
}

#[laravel::console::command]
impl CompileSchemas {
    async fn handle(self, console: &mut Console) -> Result<()> {
        let panels = laravel::resolve::<crate::Panels>().await?;
        let driver = std::sync::Arc::new(crate::engine::DatabaseDriver::default());
        let mut engine = crate::engine::SchemaEngine::new(driver);
        engine.register_scanner(crate::engine::PanelResourceScanner::new((*panels).clone()), 10);

        let json_dir = laravel::config().app.base_path.join("schemas");
        engine.register_scanner(crate::engine::JsonDirectoryScanner::new(json_dir), 20);

        let report = engine.compile(self.force).await?;
        console.note(
            "PolyPanel schema compilation complete",
            format!(
                "Created: {} | Updated: {} | Unchanged: {} | Skipped: {} | Total: {}",
                report.created.len(),
                report.updated.len(),
                report.unchanged.len(),
                report.skipped.len(),
                report.total(),
            ),
        );
        Ok(())
    }
}

/// Eject a dynamic module from `polypanel_schemas` into a native Rust migration and PolyPanel `Resource`.
#[derive(clap::Parser)]
#[command(name = "polypanel:eject")]
struct Eject {
    /// Stored `schema_key` to eject into native Rust code.
    schema_key: String,
    /// Optional struct prefix (for example `SupplierEvaluation`).
    #[arg(long)]
    name: Option<String>,
    /// Optional SQL table name (defaults to snake_case of `schema_key`).
    #[arg(long)]
    table: Option<String>,
    /// Overwrite generated files if they already exist.
    #[arg(long)]
    force: bool,
    /// Copy existing rows from `dynamic_records` into the target SQL table (after running `migrate`).
    #[arg(long)]
    migrate_data: bool,
}

#[laravel::console::command]
impl Eject {
    async fn handle(self, console: &mut Console) -> Result<()> {
        let driver = std::sync::Arc::new(crate::engine::DatabaseDriver::default());
        let engine = crate::engine::SchemaEngine::new(driver);
        let Some(record) = engine.get(&self.schema_key, None).await? else {
            return Err(Error::msg(format!(
                "schema `{}` was not found in `polypanel_schemas`",
                self.schema_key
            )));
        };

        let table = self.table.unwrap_or_else(|| record.key.replace(['-', '.'], "_"));
        let model = match self.name {
            Some(n) => identifier(&n)?,
            None => identifier(&crate::singular(&table))?,
        };
        let resource_name = format!("{model}Resource");

        let migration_code = eject_migration_stub(&record, &table);
        let resource_code = eject_resource_stub(&record, &resource_name, &table);

        let base = laravel::config().app.base_path.clone();
        migration(
            console,
            &table,
            &migration_code,
            "Run `migrate` to create the ejected SQL table.",
        )?;

        let resource_path = format!("src/admin/{table}.rs");
        if write(&base, &resource_path, &resource_code, self.force, console)? {
            register_in_panel(&base, &table, &resource_name, "resource", console)?;
        }

        if self.migrate_data {
            let copied = migrate_dynamic_data_to_table(&record, &table).await?;
            console.note(
                "PolyPanel eject data migration",
                format!("Migrated {copied} record(s) from `dynamic_records` into `{table}`."),
            );
        }

        Ok(())
    }
}

/// Generate a native `laravel::db` migration from a dynamic [`SchemaRecord`](crate::engine::SchemaRecord).
pub fn eject_migration_stub(record: &crate::engine::SchemaRecord, table: &str) -> String {
    use serde_json::Value;

    let soft_deletes = record
        .schema
        .get("resource")
        .and_then(|r| r.get("softDeletes"))
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let mut lines = Vec::new();
    for field in crate::dynamic::SchemaValidatorNormalizer::flatten_form_fields(&record.schema) {
        let Some(obj) = field.as_object() else {
            continue;
        };
        let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
        if name.is_empty() || matches!(name, "id" | "created_at" | "updated_at" | "deleted_at") {
            continue;
        }
        let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("text");
        let required = obj.get("required").and_then(Value::as_bool).unwrap_or(false);
        let indexed = obj.get("indexed").and_then(Value::as_bool).unwrap_or(false);

        let mut def = match kind {
            "textarea" | "rich_editor" | "markdown_editor" | "code_editor" | "tags_input" | "key_value"
            | "checkbox_list" | "repeater" | "builder" => format!("table.text(\"{name}\")"),
            "number" | "slider" => format!("table.double(\"{name}\")"),
            "toggle" | "checkbox" => format!("table.boolean(\"{name}\").default(false)"),
            "date" => format!("table.string(\"{name}\")"),
            "date_time" => format!("table.timestamp(\"{name}\")"),
            _ => format!("table.string(\"{name}\")"),
        };
        if !required && !matches!(kind, "toggle" | "checkbox") {
            def.push_str(".nullable()");
        }
        if indexed {
            def.push_str(".index()");
        }
        lines.push(format!("            {def};"));
    }
    if soft_deletes {
        lines.push("            table.timestamp(\"deleted_at\").nullable();".to_owned());
    }
    let body = lines.join("\n");

    format!(
        r#"use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {{
    tx.schema()
        .create("{table}", |table| {{
            table.id();
{body}
            table.timestamps();
        }})
        .await
}}

pub async fn rollback(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {{
    tx.schema().drop_if_exists("{table}").await
}}
"#
    )
}

/// Generate a native Rust `Resource` implementation from a dynamic [`SchemaRecord`](crate::engine::SchemaRecord).
pub fn eject_resource_stub(record: &crate::engine::SchemaRecord, resource_name: &str, table: &str) -> String {
    use serde_json::Value;

    let mut form_lines = Vec::new();
    for field in crate::dynamic::SchemaValidatorNormalizer::flatten_form_fields(&record.schema) {
        let Some(obj) = field.as_object() else {
            continue;
        };
        let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
        if name.is_empty() || matches!(name, "id" | "created_at" | "updated_at" | "deleted_at") {
            continue;
        }
        let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("text");
        let required = obj.get("required").and_then(Value::as_bool).unwrap_or(false);

        let mut expr = match kind {
            "email" => format!("TextInput::make(\"{name}\").email()"),
            "password" => format!("TextInput::make(\"{name}\").password()"),
            "number" | "slider" => format!("TextInput::make(\"{name}\").numeric()"),
            "textarea" => format!("Textarea::make(\"{name}\")"),
            "select" => format!("Select::make(\"{name}\")"),
            "toggle" => format!("Toggle::make(\"{name}\")"),
            "checkbox" => format!("Checkbox::make(\"{name}\")"),
            "date" => format!("DatePicker::make(\"{name}\")"),
            "date_time" => format!("DateTimePicker::make(\"{name}\")"),
            "rich_editor" => format!("RichEditor::make(\"{name}\")"),
            "markdown_editor" => format!("MarkdownEditor::make(\"{name}\")"),
            "tags_input" => format!("TagsInput::make(\"{name}\")"),
            "color_picker" => format!("ColorPicker::make(\"{name}\")"),
            "file_upload" => format!("FileUpload::make(\"{name}\")"),
            _ => format!("TextInput::make(\"{name}\")"),
        };
        if required {
            expr.push_str(".required()");
        }
        form_lines.push(format!("            {expr},"));
    }

    let mut col_lines = Vec::new();
    if let Some(cols) = record
        .schema
        .get("table")
        .and_then(|t| t.get("columns"))
        .and_then(Value::as_array)
    {
        for col_val in cols {
            let Some(obj) = col_val.as_object() else {
                continue;
            };
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            let fmt = obj
                .get("format")
                .and_then(|f| f.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("text");
            let mut expr = match fmt {
                "boolean" => format!("IconColumn::make(\"{name}\").boolean()"),
                "image" => format!("ImageColumn::make(\"{name}\")"),
                "badge" => format!("TextColumn::make(\"{name}\").badge()"),
                "money" => {
                    let cur = obj
                        .get("format")
                        .and_then(|f| f.get("currency"))
                        .and_then(Value::as_str)
                        .unwrap_or("USD");
                    format!("TextColumn::make(\"{name}\").money(\"{cur}\")")
                }
                "date" => format!("TextColumn::make(\"{name}\").date()"),
                "date_time" => format!("TextColumn::make(\"{name}\").date_time()"),
                _ => format!("TextColumn::make(\"{name}\")"),
            };
            if obj.get("sortable").and_then(Value::as_bool).unwrap_or(false) {
                expr.push_str(".sortable()");
            }
            if obj.get("searchable").and_then(Value::as_bool).unwrap_or(false) {
                expr.push_str(".searchable()");
            }
            col_lines.push(format!("            {expr},"));
        }
    }

    let form_body = form_lines.join("\n");
    let col_body = col_lines.join("\n");
    format!(
        r#"use polypanel::prelude::*;

pub struct {resource_name};

impl Resource for {resource_name} {{
    fn model_table(&self) -> &str {{
        "{table}"
    }}

    fn form(&self, form: Form) -> Form {{
        form.columns(2).schema([
{form_body}
        ])
    }}

    fn table(&self, table: Table) -> Table {{
        table.columns([
{col_body}
        ])
    }}
}}
"#
    )
}

async fn migrate_dynamic_data_to_table(record: &crate::engine::SchemaRecord, table: &str) -> Result<usize> {
    use laravel::db::{Values, col};
    use serde_json::{Map, Value};

    let field_names: Vec<String> = crate::dynamic::SchemaValidatorNormalizer::flatten_form_fields(&record.schema)
        .into_iter()
        .filter_map(|f| {
            let name = f.get("name").and_then(Value::as_str)?.trim();
            (!name.is_empty()).then(|| name.to_owned())
        })
        .collect();

    let rows = laravel::db::table(crate::dynamic::RECORDS_TABLE)
        .filter(col("schema_key").eq(record.key.as_str()))
        .order_by(col("id"))
        .get::<crate::record::Record>()
        .await?;

    let table_owned = table.to_owned();
    let schema = record.schema.clone();
    let target_version = record.version;
    let soft_deletes = schema
        .get("resource")
        .and_then(|r| r.get("softDeletes"))
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let copied = laravel::db::transaction(async move |_tx| {
        let mut count = 0usize;
        for row in &rows {
            let mut data = match row.0.get("payload") {
                Some(Value::String(raw)) => serde_json::from_str::<Map<String, Value>>(raw).unwrap_or_default(),
                Some(Value::Object(map)) => map.clone(),
                _ => Map::new(),
            };
            let stored_ver = row.0.get("schema_version").and_then(Value::as_u64).unwrap_or(1) as u32;
            if stored_ver < target_version {
                crate::logic::DeclarativeLogic::upcast_payload(&schema, &mut data, stored_ver);
            }
            crate::logic::DeclarativeLogic::apply_computed_fields(&schema, &mut data);

            let mut values = Values::new();
            for name in &field_names {
                if let Some(val) = data.get(name) {
                    values = match val {
                        Value::Null => values.set(name.as_str(), Option::<String>::None),
                        Value::Bool(b) => values.set(name.as_str(), *b),
                        Value::Number(n) => {
                            if let Some(i) = n.as_i64() {
                                values.set(name.as_str(), i)
                            } else if let Some(f) = n.as_f64() {
                                values.set(name.as_str(), f)
                            } else {
                                values.set(name.as_str(), n.to_string())
                            }
                        }
                        Value::String(s) => values.set(name.as_str(), s.as_str()),
                        other => values.set(name.as_str(), other.to_string()),
                    };
                }
            }
            if let Some(ca) = row.0.get("created_at").and_then(Value::as_str) {
                values = values.set("created_at", ca);
            }
            if let Some(ua) = row.0.get("updated_at").and_then(Value::as_str) {
                values = values.set("updated_at", ua);
            }
            if soft_deletes && let Some(da) = row.0.get("deleted_at").and_then(Value::as_str) {
                values = values.set("deleted_at", da);
            }
            laravel::db::table(table_owned.as_str()).insert(values).await?;
            count += 1;
        }
        Ok(count)
    })
    .await?;

    Ok(copied)
}

/// List all compiled schemas stored in `polypanel_schemas`.
#[derive(clap::Parser)]
#[command(name = "polypanel:schemas")]
struct ListSchemas {
    /// Filter by source (`code`, `ai`, or `builder`).
    #[arg(long)]
    source: Option<String>,
}

#[laravel::console::command]
impl ListSchemas {
    async fn handle(self, console: &mut Console) -> Result<()> {
        let driver = std::sync::Arc::new(crate::engine::DatabaseDriver::default());
        let engine = crate::engine::SchemaEngine::new(driver);
        let records = engine.all(self.source.as_deref()).await?;

        if records.is_empty() {
            console.note(
                "PolyPanel schemas",
                "No compiled schemas found. Run `polypanel:compile` first.",
            );
            return Ok(());
        }

        let lines: Vec<String> = records
            .iter()
            .map(|r| {
                let short_hash = &r.hash[..r.hash.len().min(12)];
                format!(
                    "{}  v{}  [{} / {}]  {}",
                    r.key, r.version, r.source, r.status, short_hash
                )
            })
            .collect();
        console.note("PolyPanel schemas", lines.join("\n"));
        Ok(())
    }
}

/// Write a migration that creates `table`: `database/migrations/{now}_create_{table}_table.rs`,
/// unless a migration of that name exists.
fn migration(console: &mut Console, table: &str, contents: &str, next: &str) -> Result<()> {
    named_migration(console, &format!("create_{table}_table"), table, contents, next)
}

/// Write `database/migrations/{now}_{name}.rs` for the `table` table, unless a migration of that
/// name exists.
fn named_migration(console: &mut Console, name: &str, table: &str, contents: &str, next: &str) -> Result<()> {
    let base = laravel::config().app.base_path.clone();
    let suffix = format!("_{name}.rs");
    let existing = fs::read_dir(base.join("database/migrations"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().ends_with(&suffix));
    if existing {
        console.warn(format!("A migration for the `{table}` table already exists."));
        return Ok(());
    }
    let path = format!(
        "database/migrations/{}{suffix}",
        laravel::now().strftime("%Y_%m_%d_%H%M%S")
    );
    write(&base, &path, contents, false, console)?;
    console.note("Next steps", next);
    Ok(())
}

/// `order item` and `order_item` → `OrderItem`, or an error for a name that isn't one.
fn identifier(name: &str) -> Result<String> {
    let studly = name.studly();
    let valid = studly.chars().next().is_some_and(|first| first.is_ascii_alphabetic())
        && studly.chars().all(|character| character.is_ascii_alphanumeric());
    if valid {
        Ok(studly)
    } else {
        Err(Error::msg(format!(
            "`{name}` can only have letters and digits, and must start with a letter"
        )))
    }
}

/// Write `contents` to `path`, unless the file exists and `force` is off. Returns whether it wrote.
fn write(base: &Path, path: &str, contents: &str, force: bool, console: &mut Console) -> Result<bool> {
    let file = base.join(path);
    if file.exists() && !force {
        console.warn(format!("`{path}` already exists. Use --force to overwrite it."));
        return Ok(false);
    }
    let write = || {
        fs::create_dir_all(file.parent().expect("the path has a directory"))?;
        fs::write(&file, contents)
    };
    write().with_context(|| format!("failed to write `{path}`"))?;
    console.success(format!("Created `{path}`."));
    Ok(true)
}

/// Add `mod module;`, `pub use module::Name;`, and `.resource(Name)` or `.page(Name)` to the admin
/// module, or say how to when it can't.
fn register_in_panel(base: &Path, module: &str, name: &str, kind: &str, console: &mut Console) -> Result<()> {
    let file = base.join(ADMIN_MODULE);
    let hint = format!("Register it in your panel: `.{kind}({module}::{name})`.");
    let Ok(source) = fs::read_to_string(&file) else {
        console.info(hint);
        return Ok(());
    };
    match registered(&source, module, name, kind) {
        Some(updated) => {
            fs::write(&file, updated).with_context(|| format!("failed to write `{ADMIN_MODULE}`"))?;
            console.success(format!("Registered `{name}` in `{ADMIN_MODULE}`."));
        }
        None => console.info(hint),
    }
    Ok(())
}

/// The admin module with `name` registered, or `None` when it has no `Panel::make()` to add it to.
fn registered(source: &str, module: &str, name: &str, kind: &str) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    let panel = lines.iter().position(|line| line.contains("Panel::make()"))?;
    let indent = lines[panel].len() - lines[panel].trim_start().len() + 4;

    let declaration = format!("mod {module};");
    let modules: Vec<usize> = (0..lines.len())
        .filter(|&index| lines[index].starts_with("mod "))
        .collect();
    // Keep module declarations sorted, as rustfmt does; with none, they go before the first item.
    let (insert_at, blank_after) = match modules.iter().find(|&&index| lines[index] > declaration.as_str()) {
        _ if lines.iter().any(|line| line.trim() == declaration) => (None, false),
        Some(&index) => (Some(index), false),
        None => match modules.last() {
            Some(&last) => (Some(last + 1), false),
            None => (
                lines
                    .iter()
                    .position(|line| !line.trim().is_empty() && !line.starts_with("//")),
                true,
            ),
        },
    };

    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 3);
    for (index, line) in lines.iter().enumerate() {
        if Some(index) == insert_at {
            out.push(declaration.clone());
            if blank_after {
                out.push(String::new());
            }
        }
        out.push((*line).to_owned());
        if index == panel {
            out.push(format!("{}.{kind}({module}::{name})", " ".repeat(indent)));
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    Some(text)
}

fn page_stub(page: &str) -> String {
    format!("export {{ default }} from '@polypanel/react/pages/{page}';\n")
}

const PANEL_STUB: &str = r#"use polypanel::prelude::*;

/// The admin panel, served at `/admin`.
pub fn panel() -> Panel {
    Panel::make()
        .path("/admin")
        .brand_name("Admin")
        .build()
}
"#;

/// A column of the table a resource is generated from.
#[derive(Clone, Debug)]
struct ColumnInfo {
    name: String,
    type_name: String,
    nullable: bool,
    has_default: bool,
    auto_increment: bool,
}

/// What kind of data a column holds, judged from its database type.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Boolean,
    Integer,
    Decimal,
    Date,
    DateTime,
    Text,
    String,
}

impl ColumnInfo {
    fn kind(&self) -> Kind {
        let ty = self.type_name.to_lowercase();
        if ty.contains("bool") || ty == "tinyint(1)" || self.name.starts_with("is_") || self.name.starts_with("has_") {
            Kind::Boolean
        } else if ty.contains("timestamp") || ty.contains("datetime") {
            Kind::DateTime
        } else if ty.contains("date") {
            Kind::Date
        } else if ty.contains("int") || ty.contains("serial") {
            Kind::Integer
        } else if ["decimal", "numeric", "real", "float", "double", "money"]
            .iter()
            .any(|t| ty.contains(t))
        {
            Kind::Decimal
        } else if ty.contains("text") || ty.contains("json") || ty.contains("clob") {
            Kind::Text
        } else {
            Kind::String
        }
    }

    /// `varchar(120)` → 120.
    fn length(&self) -> Option<u32> {
        let (_, rest) = self.type_name.split_once('(')?;
        rest.trim_end_matches(')').parse().ok()
    }

    /// Columns the database or PolyPanel fills, which the form and table leave out.
    fn is_managed(&self) -> bool {
        self.auto_increment
            || self.name == "id"
            || [
                "created_at",
                "updated_at",
                "deleted_at",
                "remember_token",
                "password",
                "email_verified_at",
            ]
            .contains(&self.name.as_str())
    }

    fn required(&self) -> bool {
        !self.nullable && !self.has_default && self.kind() != Kind::Boolean
    }

    /// The related table for a `category_id` column: `categories`.
    fn relation(&self) -> Option<String> {
        self.name.strip_suffix("_id").map(|stem| stem.plural())
    }

    fn field(&self) -> String {
        let name = &self.name;
        let mut field = if let Some(table) = self.relation() {
            format!("Select::make(\"{name}\").relationship(\"{table}\", \"name\")")
        } else {
            match self.kind() {
                Kind::Boolean => format!("Toggle::make(\"{name}\")"),
                Kind::Integer | Kind::Decimal => format!("TextInput::make(\"{name}\").numeric()"),
                Kind::Date => format!("DatePicker::make(\"{name}\")"),
                Kind::DateTime => format!("DateTimePicker::make(\"{name}\")"),
                Kind::Text => format!("Textarea::make(\"{name}\").column_span_full()"),
                Kind::String => {
                    let mut field = format!("TextInput::make(\"{name}\")");
                    if name.contains("email") {
                        field.push_str(".email()");
                    }
                    if let Some(length) = self.length() {
                        field.push_str(&format!(".max_length({length})"));
                    }
                    field
                }
            }
        };
        if self.required() {
            field.push_str(".required()");
        }
        field
    }

    /// The table column, or `None` for long text, which a table doesn't show.
    fn column(&self) -> Option<String> {
        let name = &self.name;
        if let Some(stem) = self.name.strip_suffix("_id") {
            let label = stem.headline();
            return Some(format!(
                "TextColumn::make(\"{stem}.name\").label(\"{label}\").sortable()"
            ));
        }
        Some(match self.kind() {
            Kind::Boolean => format!("IconColumn::make(\"{name}\").boolean()"),
            Kind::Integer | Kind::Decimal => format!("TextColumn::make(\"{name}\").numeric().sortable()"),
            Kind::Date => format!("TextColumn::make(\"{name}\").date().sortable()"),
            Kind::DateTime => format!("TextColumn::make(\"{name}\").date_time().sortable()"),
            Kind::Text => return None,
            Kind::String => format!("TextColumn::make(\"{name}\").searchable().sortable()"),
        })
    }
}

fn resource_stub(name: &str, table: &str, columns: Option<&[ColumnInfo]>, simple: bool) -> String {
    let timestamps = columns.is_none_or(|all| all.iter().any(|column| column.name == "updated_at"));
    let columns: Vec<&ColumnInfo> = columns.unwrap_or_default().iter().filter(|c| !c.is_managed()).collect();
    let list = |items: Vec<String>, fallback: &str| {
        if items.is_empty() {
            format!("            {fallback}\n")
        } else {
            items.iter().map(|item| format!("            {item},\n")).collect()
        }
    };
    let fields = list(
        columns.iter().map(|column| column.field()).collect(),
        "TextInput::make(\"name\").required().max_length(255),",
    );
    let mut table_columns: Vec<String> = columns.iter().filter_map(|column| column.column()).collect();
    if timestamps {
        table_columns.push("TextColumn::make(\"updated_at\").label(\"Last updated\").date_time().sortable()".into());
    }
    let table_columns = list(table_columns, "");
    let relations: Vec<String> = columns
        .iter()
        .filter_map(|column| {
            let table = column.relation()?;
            let stem = column.name.strip_suffix("_id")?;
            Some(format!("BelongsTo::make(\"{stem}\", \"{table}\")"))
        })
        .collect();
    let relations = if relations.is_empty() {
        String::new()
    } else {
        format!(
            "\n    fn relations(&self) -> Vec<BelongsTo> {{\n        vec![{}]\n    }}\n",
            relations.join(", ")
        )
    };
    let title = if columns.is_empty() {
        Some("name")
    } else {
        columns
            .iter()
            .find(|column| ["name", "title", "label"].contains(&column.name.as_str()))
            .map(|column| column.name.as_str())
    };
    let title = title.map_or_else(String::new, |title| {
        format!("\n    fn record_title_attribute(&self) -> Option<&str> {{\n        Some(\"{title}\")\n    }}\n")
    });

    let simple = if simple {
        "\n    fn simple(&self) -> bool {\n        true\n    }\n"
    } else {
        ""
    };

    format!(
        r#"use polypanel::prelude::*;

pub struct {name};

impl Resource for {name} {{
    fn model_table(&self) -> &str {{
        "{table}"
    }}
{title}{simple}{relations}
    fn form(&self, form: Form) -> Form {{
        form.schema([
{fields}        ])
    }}

    fn table(&self, table: Table) -> Table {{
        table.columns([
{table_columns}        ])
    }}
}}
"#
    )
}

fn page_stub_rust(name: &str, page: &str) -> String {
    let slug = page.kebab();
    let title = page.headline();
    format!(
        r#"use polypanel::prelude::*;

pub struct {name};

impl CustomPage for {name} {{
    fn slug(&self) -> &str {{
        "{slug}"
    }}

    fn title(&self) -> String {{
        "{title}".into()
    }}

    fn component(&self) -> &str {{
        "Admin/{page}"
    }}

    fn navigation_icon(&self) -> &str {{
        "document-text"
    }}
}}
"#
    )
}

fn plugin_stub(name: &str, id: &str) -> String {
    format!(
        r#"//! The `{id}` plugin. Its React half is `resources/js/plugins/{id}.tsx`.

use laravel::prelude::*;
use serde_json::{{Value, json}};
use polypanel::prelude::*;

/// Add it to a panel with `.plugin({name}::make())`. Give it options as fields set by builder
/// methods, such as `{name}::make().label("..")`, and read them in `register`.
pub struct {name} {{
    label: String,
}}

impl {name} {{
    pub fn make() -> Self {{
        Self {{
            label: "{id}".into(),
        }}
    }}
}}

impl Plugin for {name} {{
    fn id(&self) -> &str {{
        "{id}"
    }}

    /// Add the plugin's parts with the panel builder's methods: `.resource(..)`, `.page(..)`,
    /// `.widget(..)`, `.translations(..)`, `.stylesheet(..)`, and more.
    fn register(&self, panel: PanelBuilder) -> PanelBuilder {{
        panel
            .render_hook(
                RenderHook::TopbarEnd,
                HookComponent::make("{id}-badge").prop("label", self.label.as_str()),
            )
            .routes(|route| {{
                route.get("/{id}/status", status);
            }})
    }}

    // A plugin with tables of its own answers its migrations, which `migrate` runs:
    //
    // laravel::db::migrations!(fn migrations = "database/plugins/{id}");
    //
    // fn migrations(&self) -> Option<laravel::db::Migrations> {{
    //     Some(migrations())
    // }}
}}

/// `GET /{{panel}}/{id}/status`, behind the panel's login.
async fn status(panel: CurrentPanel) -> laravel::Result<Json<Value>> {{
    Ok(Json(json!({{ "plugin": "{id}", "panel": panel.id() }})))
}}
"#
    )
}

fn plugin_component_stub(name: &str, id: &str, title: &str) -> String {
    format!(
        r#"import {{ definePlugin, type HookComponentProps, useT }} from '@polypanel/react';

/** The browser half of `{name}`: the components its Rust half names. */
export default definePlugin({{
    id: '{id}',
    components: {{ '{id}-badge': Badge }},
}});

function Badge({{ props }}: HookComponentProps) {{
    const t = useT();
    return (
        <span className="rounded-full bg-(--polypanel-primary-50) px-2.5 py-1 text-xs font-medium text-(--polypanel-primary-700)">
            {{t(typeof props.label === 'string' ? props.label : '{title}')}}
        </span>
    );
}}
"#
    )
}

fn page_component_stub(page: &str) -> String {
    format!(
        r#"import {{ Layout, useT, type PanelProps }} from '@polypanel/react';

type Props = {{
    panel: PanelProps;
    title: string;
}};

export default function {page}({{ panel, title }}: Props) {{
    const t = useT();

    return (
        <Layout panel={{panel}} title={{t(title)}}>
            <div className="rounded-xl bg-surface p-6 shadow-sm ring-1 ring-gray-950/5">
                <p className="text-sm text-gray-500">{{t('Build your page here.')}}</p>
            </div>
        </Layout>
    );
}}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(name: &str, type_name: &str, nullable: bool) -> ColumnInfo {
        ColumnInfo {
            name: name.into(),
            type_name: type_name.into(),
            nullable,
            has_default: false,
            auto_increment: false,
        }
    }

    #[test]
    fn identifiers() {
        assert_eq!(identifier("order_item").unwrap(), "OrderItem");
        assert_eq!(identifier("Product").unwrap(), "Product");
        assert!(identifier("9lives").is_err());
        assert!(identifier("a-b/c").is_err());
    }

    #[test]
    fn generated_resources_follow_the_columns() {
        let columns = [
            ColumnInfo {
                auto_increment: true,
                ..column("id", "integer", false)
            },
            column("name", "varchar(120)", false),
            column("email", "varchar", true),
            column("price", "numeric(10, 2)", false),
            column("category_id", "integer", true),
            column("is_active", "tinyint(1)", false),
            column("notes", "text", true),
            column("published_at", "datetime", true),
            column("created_at", "datetime", true),
        ];
        let stub = resource_stub("ProductResource", "products", Some(&columns), false);

        assert!(stub.contains("TextInput::make(\"name\").max_length(120).required(),"));
        assert!(stub.contains("TextInput::make(\"email\").email(),"));
        assert!(stub.contains("Select::make(\"category_id\").relationship(\"categories\", \"name\"),"));
        assert!(stub.contains("BelongsTo::make(\"category\", \"categories\")"));
        assert!(stub.contains("TextColumn::make(\"category.name\").label(\"Category\").sortable(),"));
        assert!(stub.contains("Toggle::make(\"is_active\"),"));
        assert!(stub.contains("IconColumn::make(\"is_active\").boolean(),"));
        assert!(stub.contains("Textarea::make(\"notes\").column_span_full(),"));
        assert!(stub.contains("DateTimePicker::make(\"published_at\"),"));
        assert!(!stub.contains("make(\"id\")"));
        assert!(!stub.contains("make(\"created_at\")"));
        assert!(!stub.contains("updated_at"), "the table has no updated_at column");
        assert!(!stub.contains("fn simple"));
    }

    #[test]
    fn simple_resources_say_so() {
        let stub = resource_stub("TagResource", "tags", None, true);
        assert!(stub.contains("    fn simple(&self) -> bool {\n        true\n    }\n"));
        assert!(stub.contains("fn form(&self, form: Form) -> Form"));
    }

    #[test]
    fn plugin_stubs_name_both_halves() {
        let rust = plugin_stub("BlogPlugin", "blog");
        assert!(rust.contains("pub struct BlogPlugin {"));
        assert!(rust.contains("impl Plugin for BlogPlugin {"));
        assert!(rust.contains("        \"blog\"\n"));
        assert!(rust.contains("HookComponent::make(\"blog-badge\")"));
        assert!(rust.contains("route.get(\"/blog/status\", status);"));
        let react = plugin_component_stub("BlogPlugin", "blog", "Blog");
        assert!(react.contains("id: 'blog',"));
        assert!(react.contains("components: { 'blog-badge': Badge },"));

        let source =
            "use polypanel::prelude::*;\n\npub fn panel() -> Panel {\n    Panel::make()\n        .build()\n}\n";
        let updated = registered(source, "blog", "BlogPlugin::make()", "plugin").unwrap();
        assert!(updated.contains("        .plugin(blog::BlogPlugin::make())\n"));
    }

    #[test]
    fn registering_adds_the_module_and_the_resource() {
        let source = "use polypanel::prelude::*;\n\npub fn panel() -> Panel {\n    Panel::make()\n        .path(\"/admin\")\n        .build()\n}\n";
        let updated = registered(source, "products", "ProductResource", "resource").unwrap();
        assert_eq!(
            updated,
            "mod products;\n\nuse polypanel::prelude::*;\n\npub fn panel() -> Panel {\n    Panel::make()\n        .resource(products::ProductResource)\n        .path(\"/admin\")\n        .build()\n}\n"
        );

        let again = registered(&updated, "orders", "OrderResource", "resource").unwrap();
        assert!(again.starts_with("mod orders;\nmod products;\n\nuse"));
        assert!(registered("fn main() {}", "orders", "OrderResource", "resource").is_none());
    }

    #[test]
    fn eject_stubs_generate_migration_and_resource() {
        let record = crate::engine::SchemaRecord {
            key: "smart_invoices".to_owned(),
            version: 2,
            hash: "abc".to_owned(),
            source: "builder".to_owned(),
            status: "published".to_owned(),
            schema: serde_json::json!({
                "resource": { "slug": "smart-invoices", "softDeletes": true },
                "form": {
                    "columns": 2,
                    "fields": [
                        { "name": "invoice_no", "kind": "text", "required": true, "indexed": true },
                        { "name": "total_amount", "kind": "number", "required": false },
                        { "name": "is_paid", "kind": "toggle", "required": false }
                    ]
                },
                "table": {
                    "columns": [
                        { "name": "invoice_no", "sortable": true, "searchable": true, "format": { "type": "text" } },
                        { "name": "total_amount", "sortable": true, "format": { "type": "money", "currency": "USD" } },
                        { "name": "is_paid", "format": { "type": "boolean" } }
                    ]
                }
            }),
        };

        let mig = eject_migration_stub(&record, "smart_invoices");
        assert!(mig.contains(".create(\"smart_invoices\""));
        assert!(mig.contains("table.string(\"invoice_no\").index();"));
        assert!(mig.contains("table.double(\"total_amount\").nullable();"));
        assert!(mig.contains("table.boolean(\"is_paid\").default(false);"));
        assert!(mig.contains("table.timestamp(\"deleted_at\").nullable();"));

        let res = eject_resource_stub(&record, "SmartInvoiceResource", "smart_invoices");
        assert!(res.contains("pub struct SmartInvoiceResource;"));
        assert!(res.contains("TextInput::make(\"invoice_no\").required(),"));
        assert!(res.contains("TextColumn::make(\"total_amount\").money(\"USD\").sortable(),"));
        assert!(res.contains("IconColumn::make(\"is_paid\").boolean(),"));
    }
}
