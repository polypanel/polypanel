//! Schema compilation pipeline and versioned schema store for PolyPanel.
//!
//! Inspired by `o-engine`'s `Scanners → Filters → Driver` architecture and aligned with the
//! `polypanel/laravel` `SchemaEngine`: compiles code-defined resources and declarative `*.json`
//! files into canonical JSON schemas stored with SHA-256 hash deduplication, explicit version
//! history, and protection for AI- or builder-managed schemas.

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, RwLock};

use laravel::db::{Values, col};
use laravel::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::forms::Form;
use crate::infolists::Infolist;
use crate::panel::Panels;
use crate::tables::Table;

/// The database table compiled schemas are saved in.
pub const TABLE: &str = "polypanel_schemas";

/// Migration written by `polypanel:schemas-table`.
pub(crate) const MIGRATION: &str = r#"use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("polypanel_schemas", |table| {
            table.id();
            table.string("schema_key").index();
            table.integer("schema_version").default(1);
            table.string("tenant_id").nullable().index();
            table.string("schema_hash").index();
            table.string("source").default("code").index();
            table.string("status").default("published").index();
            table.text("schema_json");
            table.timestamps();
            table.index(["schema_key", "tenant_id", "schema_version"]);
        })
        .await
}

pub async fn rollback(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().drop_if_exists("polypanel_schemas").await
}
"#;

/// Boxed future returned by async engine traits.
pub type EngineFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

/// Immutable record of a compiled or runtime-registered schema.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SchemaRecord {
    pub key: String,
    pub version: u32,
    pub hash: String,
    pub source: String,
    pub status: String,
    pub schema: Value,
}

/// Outcome of persisting a single schema into a [`SchemaDriver`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PutStatus {
    Created,
    Updated,
    Unchanged,
    Skipped,
}

/// Result of [`SchemaDriver::put`].
#[derive(Clone, Debug, PartialEq)]
pub struct PutOutcome {
    pub status: PutStatus,
    pub record: SchemaRecord,
}

/// Summary of a [`SchemaEngine::compile`] run.
#[derive(Clone, Debug, Default)]
pub struct CompileReport {
    pub created: Vec<SchemaRecord>,
    pub updated: Vec<SchemaRecord>,
    pub unchanged: Vec<SchemaRecord>,
    pub skipped: Vec<SchemaRecord>,
}

impl CompileReport {
    pub fn record(&mut self, outcome: PutOutcome) {
        match outcome.status {
            PutStatus::Created => self.created.push(outcome.record),
            PutStatus::Updated => self.updated.push(outcome.record),
            PutStatus::Unchanged => self.unchanged.push(outcome.record),
            PutStatus::Skipped => self.skipped.push(outcome.record),
        }
    }

    pub fn total(&self) -> usize {
        self.created.len() + self.updated.len() + self.unchanged.len() + self.skipped.len()
    }
}

/// Storage backend for compiled schemas (in-memory or database).
pub trait SchemaDriver: Send + Sync {
    /// Persist a schema. Implementations must deduplicate by SHA-256 hash and protect non-`code`
    /// schemas (such as `ai` or `builder`) when `source == "code"` unless `force` is `true`.
    fn put<'a>(
        &'a self,
        key: &'a str,
        schema: Value,
        source: &'a str,
        status: &'a str,
        force: bool,
    ) -> EngineFuture<'a, PutOutcome>;

    /// Load the latest (or a specific) version of a schema, returning `None` if not found.
    fn get<'a>(&'a self, key: &'a str, version: Option<u32>) -> EngineFuture<'a, Option<SchemaRecord>>;

    /// List the latest version of every stored schema, optionally filtered by `source`.
    fn all<'a>(&'a self, source: Option<&'a str>) -> EngineFuture<'a, Vec<SchemaRecord>>;

    /// List all stored versions of a single schema key ordered newest-first.
    fn versions<'a>(&'a self, key: &'a str) -> EngineFuture<'a, Vec<SchemaRecord>>;

    /// Remove all versions of a schema.
    fn forget<'a>(&'a self, key: &'a str) -> EngineFuture<'a, ()>;
}

/// Discovers canonical JSON schemas during compilation.
pub trait SchemaScanner: Send + Sync {
    fn name(&self) -> String;

    fn scan(&self) -> EngineFuture<'_, Vec<(String, Value)>>;
}

/// Transforms or enriches a compiled schema before it is persisted.
pub trait SchemaFilter: Send + Sync {
    fn apply(&self, key: &str, schema: Value) -> Value;
}

/// Compute a deterministic SHA-256 hex digest of a JSON value.
pub fn sha256_json(value: &Value) -> String {
    let bytes = serde_json::to_vec(value).unwrap_or_default();
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// Thread-safe in-memory [`SchemaDriver`] for tests and lightweight runtimes.
///
/// Schemas saved while a tenant is active belong to that tenant. Schemas compiled from code
/// outside a tenant are shared: tenants read them until they save their own version of the key.
#[derive(Default)]
pub struct MemoryDriver {
    /// Versions, oldest first, by tenant scope and key.
    store: RwLock<HashMap<(String, String), Vec<SchemaRecord>>>,
}

/// Storage scope of the active tenant, or an empty string outside a tenant or an application.
fn tenant_scope() -> String {
    if laravel::context::Context::current().is_none() {
        return String::new();
    }
    crate::tenancy::current()
        .map(|tenant| format!("{}:{}", tenant.mode.as_str(), tenant.id_string().unwrap_or_default()))
        .unwrap_or_default()
}

/// Versions of `key` that `scope` can read, oldest first: its own, preceded by the shared
/// versions they were based on.
fn visible_versions(store: &HashMap<(String, String), Vec<SchemaRecord>>, scope: &str, key: &str) -> Vec<SchemaRecord> {
    let versions = |scope: &str| {
        store
            .get(&(scope.to_owned(), key.to_owned()))
            .cloned()
            .unwrap_or_default()
    };
    let own = versions(scope);
    if scope.is_empty() {
        return own;
    }
    let oldest = own.first().map_or(u32::MAX, |record| record.version);
    let mut visible: Vec<SchemaRecord> = versions("")
        .into_iter()
        .filter(|record| record.source == "code" && record.version < oldest)
        .collect();
    visible.extend(own);
    visible
}

impl MemoryDriver {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SchemaDriver for MemoryDriver {
    fn put<'a>(
        &'a self,
        key: &'a str,
        schema: Value,
        source: &'a str,
        status: &'a str,
        force: bool,
    ) -> EngineFuture<'a, PutOutcome> {
        Box::pin(async move {
            let hash = sha256_json(&schema);
            let mut store = self
                .store
                .write()
                .map_err(|_| Error::msg("schema store lock poisoned"))?;
            let scope = tenant_scope();
            let latest = visible_versions(&store, &scope, key).pop();
            let versions = store.entry((scope, key.to_owned())).or_default();

            if let Some(latest) = latest {
                if source == "code" && latest.source != "code" && !force {
                    return Ok(PutOutcome {
                        status: PutStatus::Skipped,
                        record: latest,
                    });
                }

                if latest.hash == hash && latest.status == status {
                    return Ok(PutOutcome {
                        status: PutStatus::Unchanged,
                        record: latest,
                    });
                }

                let record = SchemaRecord {
                    key: key.to_owned(),
                    version: latest.version + 1,
                    hash,
                    source: source.to_owned(),
                    status: status.to_owned(),
                    schema,
                };
                versions.push(record.clone());
                return Ok(PutOutcome {
                    status: PutStatus::Updated,
                    record,
                });
            }

            let record = SchemaRecord {
                key: key.to_owned(),
                version: 1,
                hash,
                source: source.to_owned(),
                status: status.to_owned(),
                schema,
            };
            versions.push(record.clone());
            Ok(PutOutcome {
                status: PutStatus::Created,
                record,
            })
        })
    }

    fn get<'a>(&'a self, key: &'a str, version: Option<u32>) -> EngineFuture<'a, Option<SchemaRecord>> {
        Box::pin(async move {
            let store = self
                .store
                .read()
                .map_err(|_| Error::msg("schema store lock poisoned"))?;
            let mut versions = visible_versions(&store, &tenant_scope(), key);
            Ok(match version {
                Some(v) => versions.into_iter().find(|r| r.version == v),
                None => versions.pop(),
            })
        })
    }

    fn all<'a>(&'a self, source: Option<&'a str>) -> EngineFuture<'a, Vec<SchemaRecord>> {
        Box::pin(async move {
            let store = self
                .store
                .read()
                .map_err(|_| Error::msg("schema store lock poisoned"))?;
            let scope = tenant_scope();
            let keys: std::collections::HashSet<&String> = store
                .keys()
                .filter(|(owner, _)| owner.is_empty() || *owner == scope)
                .map(|(_, key)| key)
                .collect();
            let mut records: Vec<SchemaRecord> = keys
                .into_iter()
                .filter_map(|key| visible_versions(&store, &scope, key).pop())
                .filter(|record| source.is_none_or(|s| record.source == s))
                .collect();
            records.sort_by(|a, b| a.key.cmp(&b.key));
            Ok(records)
        })
    }

    fn versions<'a>(&'a self, key: &'a str) -> EngineFuture<'a, Vec<SchemaRecord>> {
        Box::pin(async move {
            let store = self
                .store
                .read()
                .map_err(|_| Error::msg("schema store lock poisoned"))?;
            let mut list = visible_versions(&store, &tenant_scope(), key);
            list.reverse();
            Ok(list)
        })
    }

    fn forget<'a>(&'a self, key: &'a str) -> EngineFuture<'a, ()> {
        Box::pin(async move {
            let mut store = self
                .store
                .write()
                .map_err(|_| Error::msg("schema store lock poisoned"))?;
            store.remove(&(tenant_scope(), key.to_owned()));
            Ok(())
        })
    }
}

/// Database-backed [`SchemaDriver`] persisting versioned schemas in `polypanel_schemas` with
/// in-memory read memoization.
///
/// In a single-database tenant, schemas compiled from code outside a tenant (`tenant_id` null) are
/// shared: the tenant reads them until it saves its own version of the key.
pub struct DatabaseDriver {
    table: String,
    memo: RwLock<HashMap<String, SchemaRecord>>,
}

impl Default for DatabaseDriver {
    fn default() -> Self {
        Self::new(TABLE)
    }
}

impl DatabaseDriver {
    pub fn new(table: impl Into<String>) -> Self {
        Self {
            table: table.into(),
            memo: RwLock::new(HashMap::new()),
        }
    }

    pub fn clear_memo(&self) {
        if let Ok(mut memo) = self.memo.write() {
            memo.clear();
        }
    }

    fn active_tenant_id() -> Option<String> {
        crate::tenancy::current().and_then(|t| if t.is_single_database() { t.id_string() } else { None })
    }

    fn memo_prefix() -> String {
        let conn = laravel::db::manager().default_connection_name();
        let tid = Self::active_tenant_id().unwrap_or_else(|| "global".to_owned());
        format!("{conn}|{tid}|")
    }

    async fn has_tenant_column(&self) -> bool {
        match laravel::db::default_connection() {
            Ok(c) => c
                .schema()
                .columns(self.table.clone())
                .await
                .is_ok_and(|cols| cols.iter().any(|col| col.name == "tenant_id")),
            Err(_) => false,
        }
    }

    async fn scoped_query(&self) -> laravel::db::Builder {
        let mut query = laravel::db::table(self.table.as_str());
        if self.has_tenant_column().await {
            if let Some(tid) = Self::active_tenant_id() {
                query = query.filter(col("tenant_id").eq(tid));
            } else {
                query = query.filter(col("tenant_id").is_null());
            }
        }
        query
    }

    /// Code-compiled schemas shared with the active tenant, or `None` outside a tenant.
    async fn shared_query(&self) -> Option<laravel::db::Builder> {
        if Self::active_tenant_id().is_none() || !self.has_tenant_column().await {
            return None;
        }
        Some(
            laravel::db::table(self.table.as_str())
                .filter(col("tenant_id").is_null())
                .filter(col("source").eq("code")),
        )
    }

    /// The oldest version of `key` the active tenant saved itself.
    async fn oldest_own_version(&self, key: &str) -> Result<Option<i64>> {
        let row = self
            .scoped_query()
            .await
            .filter(col("schema_key").eq(key))
            .order_by(col("schema_version"))
            .first::<crate::record::Record>()
            .await?;
        Ok(row.and_then(|row| row.0.get("schema_version").and_then(Value::as_i64)))
    }

    /// The shared version of `key` a tenant falls back to: the latest one while the tenant has
    /// none of its own, or a specific one its own versions were based on.
    async fn shared_row(&self, key: &str, version: Option<u32>) -> Result<Option<crate::record::Record>> {
        let Some(query) = self.shared_query().await else {
            return Ok(None);
        };
        let mut query = query.filter(col("schema_key").eq(key));
        if let Some(version) = version.map(i64::from) {
            if self
                .oldest_own_version(key)
                .await?
                .is_some_and(|oldest| version >= oldest)
            {
                return Ok(None);
            }
            query = query.filter(col("schema_version").eq(version));
        }
        query.order_by(col("schema_version").desc()).first().await
    }

    fn hydrate(row: &crate::record::Record) -> Result<SchemaRecord> {
        let map = &row.0;
        let key = map
            .get("schema_key")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::msg("missing schema_key"))?
            .to_owned();
        let version = map.get("schema_version").and_then(Value::as_i64).unwrap_or(1).max(1) as u32;
        let hash = map
            .get("schema_hash")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let source = map.get("source").and_then(Value::as_str).unwrap_or("code").to_owned();
        let status = map
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("published")
            .to_owned();
        let schema = match map.get("schema_json") {
            Some(Value::String(raw)) => serde_json::from_str(raw).unwrap_or(Value::Null),
            Some(other) => other.clone(),
            None => Value::Null,
        };

        Ok(SchemaRecord {
            key,
            version,
            hash,
            source,
            status,
            schema,
        })
    }
}

impl SchemaDriver for DatabaseDriver {
    fn put<'a>(
        &'a self,
        key: &'a str,
        schema: Value,
        source: &'a str,
        status: &'a str,
        force: bool,
    ) -> EngineFuture<'a, PutOutcome> {
        Box::pin(async move {
            let hash = sha256_json(&schema);
            let latest = self.get(key, None).await?;

            let (version, outcome) = if let Some(existing) = latest {
                if source == "code" && existing.source != "code" && !force {
                    return Ok(PutOutcome {
                        status: PutStatus::Skipped,
                        record: existing,
                    });
                }

                if existing.hash == hash && existing.status == status {
                    return Ok(PutOutcome {
                        status: PutStatus::Unchanged,
                        record: existing,
                    });
                }

                (existing.version + 1, PutStatus::Updated)
            } else {
                (1, PutStatus::Created)
            };

            let encoded = serde_json::to_string(&schema)?;
            let now = laravel::time::Timestamp::now().to_string();
            let mut values = Values::new()
                .set("schema_key", key)
                .set("schema_version", i64::from(version))
                .set("schema_hash", hash.as_str())
                .set("source", source)
                .set("status", status)
                .set("schema_json", encoded)
                .set("created_at", now.as_str())
                .set("updated_at", now.as_str());

            if self.has_tenant_column().await
                && let Some(tid) = Self::active_tenant_id()
            {
                values = values.set("tenant_id", tid);
            }

            laravel::db::table(self.table.as_str()).insert(values).await?;

            let record = SchemaRecord {
                key: key.to_owned(),
                version,
                hash,
                source: source.to_owned(),
                status: status.to_owned(),
                schema,
            };

            let prefix = Self::memo_prefix();
            if let Ok(mut memo) = self.memo.write() {
                if Self::active_tenant_id().is_none() {
                    // Tenants may have memoized the shared version this one replaces.
                    memo.clear();
                }
                memo.insert(format!("{prefix}{key}:latest"), record.clone());
                memo.insert(format!("{prefix}{key}:{version}"), record.clone());
            }

            Ok(PutOutcome {
                status: outcome,
                record,
            })
        })
    }

    fn get<'a>(&'a self, key: &'a str, version: Option<u32>) -> EngineFuture<'a, Option<SchemaRecord>> {
        Box::pin(async move {
            let prefix = Self::memo_prefix();
            let memo_key = match version {
                Some(v) => format!("{prefix}{key}:{v}"),
                None => format!("{prefix}{key}:latest"),
            };
            if let Ok(memo) = self.memo.read()
                && let Some(cached) = memo.get(&memo_key)
            {
                return Ok(Some(cached.clone()));
            }

            let mut query = self.scoped_query().await.filter(col("schema_key").eq(key));
            if let Some(v) = version {
                query = query.filter(col("schema_version").eq(i64::from(v)));
            } else {
                query = query.order_by(col("schema_version").desc());
            }

            let row = match query.first::<crate::record::Record>().await? {
                Some(row) => Some(row),
                None => self.shared_row(key, version).await?,
            };
            let Some(row) = row else {
                return Ok(None);
            };
            let record = Self::hydrate(&row)?;

            if let Ok(mut memo) = self.memo.write() {
                memo.insert(memo_key, record.clone());
            }

            Ok(Some(record))
        })
    }

    fn all<'a>(&'a self, source: Option<&'a str>) -> EngineFuture<'a, Vec<SchemaRecord>> {
        Box::pin(async move {
            let mut rows = self
                .scoped_query()
                .await
                .order_by(col("schema_key"))
                .order_by(col("schema_version").desc())
                .get::<crate::record::Record>()
                .await?;
            if let Some(shared) = self.shared_query().await {
                // After the tenant's own rows, so those win for the keys it has.
                rows.extend(
                    shared
                        .order_by(col("schema_version").desc())
                        .get::<crate::record::Record>()
                        .await?,
                );
            }

            let mut latest_by_key: Vec<SchemaRecord> = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for row in &rows {
                let record = Self::hydrate(row)?;
                if !seen.insert(record.key.clone()) {
                    continue;
                }
                if source.is_some_and(|s| record.source != s) {
                    continue;
                }
                latest_by_key.push(record);
            }
            latest_by_key.sort_by(|a, b| a.key.cmp(&b.key));

            Ok(latest_by_key)
        })
    }

    fn versions<'a>(&'a self, key: &'a str) -> EngineFuture<'a, Vec<SchemaRecord>> {
        Box::pin(async move {
            let mut rows = self
                .scoped_query()
                .await
                .filter(col("schema_key").eq(key))
                .order_by(col("schema_version").desc())
                .get::<crate::record::Record>()
                .await?;
            if let Some(shared) = self.shared_query().await {
                let mut shared = shared.filter(col("schema_key").eq(key));
                if let Some(oldest) = self.oldest_own_version(key).await? {
                    shared = shared.filter(col("schema_version").lt(oldest));
                }
                rows.extend(
                    shared
                        .order_by(col("schema_version").desc())
                        .get::<crate::record::Record>()
                        .await?,
                );
            }
            rows.iter().map(Self::hydrate).collect()
        })
    }

    fn forget<'a>(&'a self, key: &'a str) -> EngineFuture<'a, ()> {
        Box::pin(async move {
            self.scoped_query()
                .await
                .filter(col("schema_key").eq(key))
                .delete()
                .await?;
            let prefix = format!("{}{key}:", Self::memo_prefix());
            if let Ok(mut memo) = self.memo.write() {
                if Self::active_tenant_id().is_none() {
                    // Tenants may have memoized the shared version that is gone now.
                    memo.clear();
                }
                memo.retain(|k, _| !k.starts_with(&prefix));
            }
            Ok(())
        })
    }
}

/// Scans all registered [`Panels`] and compiles every [`Resource`](crate::Resource) into a
/// canonical JSON schema.
pub struct PanelResourceScanner {
    panels: Panels,
}

impl PanelResourceScanner {
    pub fn new(panels: Panels) -> Self {
        Self { panels }
    }
}

impl SchemaScanner for PanelResourceScanner {
    fn name(&self) -> String {
        "Panel resources".to_owned()
    }

    fn scan(&self) -> EngineFuture<'_, Vec<(String, Value)>> {
        Box::pin(async move {
            let mut compiled = Vec::new();
            for panel in self.panels.all() {
                for resource in panel.resources() {
                    let form = resource.form(Form::make());
                    let table = resource.table(Table::make());
                    let infolist = resource.infolist(Infolist::make());
                    let infolist = if infolist.is_empty() {
                        Infolist::from_form(&form)
                    } else {
                        infolist
                    };

                    let key = format!("{}.{}", panel.id(), resource.slug());
                    let schema = json!({
                        "panel": panel.id(),
                        "resource": {
                            "slug": resource.slug(),
                            "label": resource.model_label(),
                            "pluralLabel": resource.plural_model_label(),
                            "table": resource.model_table(),
                            "primaryKey": resource.primary_key(),
                            "navigationIcon": resource.navigation_icon(),
                            "navigationGroup": resource.navigation_group(),
                            "softDeletes": resource.soft_deletes(),
                            "simple": resource.simple(),
                        },
                        "form": form.to_json(false).await?,
                        "table": table.to_json().await?,
                        "infolist": infolist.to_json().await?,
                    });
                    compiled.push((key, schema));
                }
            }
            Ok(compiled)
        })
    }
}

/// Scans a directory of declarative `*.json` schema files (such as `schemas/`).
pub struct JsonDirectoryScanner {
    directory: PathBuf,
}

impl JsonDirectoryScanner {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }
}

impl SchemaScanner for JsonDirectoryScanner {
    fn name(&self) -> String {
        format!("JSON directory ({})", self.directory.display())
    }

    fn scan(&self) -> EngineFuture<'_, Vec<(String, Value)>> {
        Box::pin(async move {
            if !self.directory.is_dir() {
                return Ok(Vec::new());
            }

            let mut entries: Vec<PathBuf> = std::fs::read_dir(&self.directory)?
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("json"))
                .collect();
            entries.sort();

            let mut compiled = Vec::new();
            for path in entries {
                let raw = std::fs::read_to_string(&path)?;
                let value: Value = serde_json::from_str(&raw)
                    .map_err(|err| Error::msg(format!("invalid JSON schema file `{}`: {err}", path.display())))?;
                let key = value
                    .get("schema_key")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| path.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
                    .ok_or_else(|| Error::msg(format!("cannot determine schema key for `{}`", path.display())))?;
                compiled.push((key, value));
            }
            Ok(compiled)
        })
    }
}

/// Built-in declarative schema linter enforcing safety invariants before persistence.
pub struct SchemaLinter;

impl SchemaLinter {
    const ALLOWED_FIELD_KINDS: &[&str] = &[
        "text",
        "email",
        "password",
        "number",
        "textarea",
        "select",
        "toggle",
        "checkbox",
        "radio",
        "checkbox_list",
        "date",
        "date_time",
        "time",
        "tags_input",
        "key_value",
        "color_picker",
        "markdown_editor",
        "rich_editor",
        "repeater",
        "builder",
        "file_upload",
        "slider",
        "toggle_buttons",
        "code_editor",
        "one_time_code",
        "morph_to_select",
        "hidden",
        "placeholder",
        "entry",
        "custom",
        "callout",
        "text_block",
        "html",
        "image",
        "empty_state",
        "relation_table",
        "section",
        "grid",
        "flex",
        "fieldset",
        "tabs",
        "tab",
        "wizard",
        "step",
    ];

    const LAYOUT_KINDS: &[&str] = &["section", "grid", "flex", "fieldset", "tabs", "tab", "wizard", "step"];

    const ALLOWED_COLUMN_FORMATS: &[&str] = &[
        "text",
        "boolean",
        "badge",
        "date",
        "date_time",
        "money",
        "number",
        "image",
        "custom",
        "toggle",
        "checkbox",
        "color",
        "select",
        "text_input",
    ];

    /// Validate a canonical JSON schema against PolyPanel's declarative invariants.
    pub fn lint(key: &str, schema: &Value) -> Result<()> {
        let mut errors = Vec::new();
        Self::scan_unsafe(schema, "$", &mut errors);

        let mut leaf_names = std::collections::HashSet::new();
        let has_form_fields = schema
            .get("form")
            .and_then(|f| f.get("fields"))
            .and_then(Value::as_array)
            .is_some();
        if let Some(fields) = schema
            .get("form")
            .and_then(|f| f.get("fields"))
            .and_then(Value::as_array)
        {
            let mut conditions = Vec::new();
            Self::lint_fields(fields, "form.fields", &mut leaf_names, &mut conditions, &mut errors);

            for (path, target) in conditions {
                if !leaf_names.contains(&target) {
                    errors.push(format!("{path}.visibleWhen.field references unknown field `{target}`"));
                }
            }
        }

        if let Some(columns) = schema
            .get("table")
            .and_then(|t| t.get("columns"))
            .and_then(Value::as_array)
        {
            for (idx, column) in columns.iter().enumerate() {
                let Some(obj) = column.as_object() else {
                    errors.push(format!("table.columns[{idx}] must be an object"));
                    continue;
                };
                let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
                if name.is_empty() {
                    errors.push(format!("table.columns[{idx}].name must be a non-empty string"));
                }
                let format_type = obj
                    .get("format")
                    .and_then(|f| f.get("type"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if !Self::ALLOWED_COLUMN_FORMATS.contains(&format_type) {
                    errors.push(format!(
                        "table.columns[{idx}].format.type has unsupported format `{format_type}`"
                    ));
                }
            }
        }

        if let Some(workflows) = schema.get("workflows").filter(|v| !v.is_null()) {
            Self::lint_workflows(workflows, has_form_fields, &leaf_names, &mut errors);
        }

        if let Some(upcast) = schema.get("upcast").filter(|v| !v.is_null()) {
            Self::lint_upcast(upcast, &mut errors);
        }

        if !errors.is_empty() {
            return Err(Error::msg(format!(
                "schema `{key}` failed lint checks:\n- {}",
                errors.join("\n- ")
            )));
        }
        Ok(())
    }

    fn lint_fields(
        fields: &[Value],
        base: &str,
        leaf_names: &mut std::collections::HashSet<String>,
        conditions: &mut Vec<(String, String)>,
        errors: &mut Vec<String>,
    ) {
        for (idx, field) in fields.iter().enumerate() {
            let path = format!("{base}[{idx}]");
            let Some(obj) = field.as_object() else {
                errors.push(format!("{path} must be an object"));
                continue;
            };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("");
            if !Self::ALLOWED_FIELD_KINDS.contains(&kind) {
                errors.push(format!("{path}.kind has unsupported field kind `{kind}`"));
                continue;
            }
            if let Some(permissions) = obj.get("permissions").filter(|v| !v.is_null()) {
                Self::lint_permissions(permissions, &format!("{path}.permissions"), errors);
            }
            if Self::LAYOUT_KINDS.contains(&kind) {
                if let Some(children) = obj.get("schema").and_then(Value::as_array) {
                    Self::lint_fields(children, &format!("{path}.schema"), leaf_names, conditions, errors);
                }
                continue;
            }
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if name.is_empty() {
                errors.push(format!("{path}.name must be a non-empty string"));
            } else if !leaf_names.insert(name.to_owned()) {
                errors.push(format!("{path}.name duplicates existing field `{name}`"));
            }
            if let Some(target) = obj
                .get("visibleWhen")
                .and_then(|v| v.get("field"))
                .and_then(Value::as_str)
            {
                if target.trim().is_empty() {
                    errors.push(format!("{path}.visibleWhen.field must be non-empty"));
                } else {
                    conditions.push((path.clone(), target.to_owned()));
                }
            }
            if let Some(computed) = obj.get("computed").filter(|v| !v.is_null()) {
                Self::lint_expression(computed, &format!("{path}.computed"), errors, 0);
            }
            if let Some(relation) = obj.get("relation").filter(|v| !v.is_null()) {
                Self::lint_relation(relation, &format!("{path}.relation"), errors);
            }
        }
    }

    fn lint_permissions(permissions: &Value, path: &str, errors: &mut Vec<String>) {
        let Some(obj) = permissions.as_object() else {
            errors.push(format!("{path} must be an object"));
            return;
        };
        for key in obj.keys() {
            if key != "view" && key != "edit" {
                errors.push(format!(
                    "{path}.{key} is not a supported permission scope (expected `view` or `edit`)"
                ));
            }
        }
        for scope in ["view", "edit"] {
            let Some(val) = obj.get(scope).filter(|v| !v.is_null()) else {
                continue;
            };
            let valid = val
                .as_array()
                .is_some_and(|arr| arr.iter().all(|r| r.as_str().is_some_and(|s| !s.trim().is_empty())));
            if !valid {
                errors.push(format!("{path}.{scope} must be an array of non-empty role strings"));
            }
        }
    }

    fn is_valid_sql_ident(s: &str) -> bool {
        let mut chars = s.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        (first.is_ascii_alphabetic() || first == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    }

    fn lint_expression(node: &Value, path: &str, errors: &mut Vec<String>, depth: usize) {
        if depth > 32 {
            errors.push(format!("{path} exceeds maximum expression depth of 32"));
            return;
        }
        let Some(obj) = node.as_object() else {
            errors.push(format!("{path} must be an expression object"));
            return;
        };
        let op = obj.get("op").and_then(Value::as_str).unwrap_or("");
        if !crate::logic::ALLOWED_EXPRESSION_OPS.contains(&op) {
            errors.push(format!("{path}.op has unsupported expression operator `{op}`"));
            return;
        }
        if op == "field" && obj.get("name").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
            errors.push(format!("{path}.name must be a non-empty string"));
        }
        if let Some(args) = obj.get("args").and_then(Value::as_array) {
            for (idx, child) in args.iter().enumerate() {
                Self::lint_expression(child, &format!("{path}.args[{idx}]"), errors, depth + 1);
            }
        }
        if op == "if" {
            if let Some(cond) = obj.get("cond") {
                Self::lint_expression(cond, &format!("{path}.cond"), errors, depth + 1);
            }
            if let Some(then_node) = obj.get("then") {
                Self::lint_expression(then_node, &format!("{path}.then"), errors, depth + 1);
            }
            if let Some(else_node) = obj.get("else") {
                Self::lint_expression(else_node, &format!("{path}.else"), errors, depth + 1);
            }
        }
    }

    fn lint_relation(relation: &Value, path: &str, errors: &mut Vec<String>) {
        let Some(obj) = relation.as_object() else {
            errors.push(format!("{path} must be an object"));
            return;
        };
        match obj.get("target").and_then(Value::as_str).unwrap_or("") {
            "dynamic" => {
                if obj
                    .get("schema_key")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .is_empty()
                {
                    errors.push(format!("{path}.schema_key must be a non-empty string"));
                }
                if obj
                    .get("title_field")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .is_empty()
                {
                    errors.push(format!("{path}.title_field must be a non-empty string"));
                }
            }
            "table" => {
                let table = obj.get("table").and_then(Value::as_str).unwrap_or("");
                let title_col = obj.get("title_column").and_then(Value::as_str).unwrap_or("");
                let val_col = obj.get("value_column").and_then(Value::as_str).unwrap_or("id");
                if !Self::is_valid_sql_ident(table) {
                    errors.push(format!("{path}.table must be a valid SQL identifier"));
                }
                if !Self::is_valid_sql_ident(title_col) {
                    errors.push(format!("{path}.title_column must be a valid SQL identifier"));
                }
                if !Self::is_valid_sql_ident(val_col) {
                    errors.push(format!("{path}.value_column must be a valid SQL identifier"));
                }
            }
            _ => {
                errors.push(format!("{path}.target must be either `dynamic` or `table`"));
            }
        }
    }

    fn lint_workflows(
        workflow: &Value,
        has_form_fields: bool,
        leaf_names: &std::collections::HashSet<String>,
        errors: &mut Vec<String>,
    ) {
        let Some(obj) = workflow.as_object() else {
            errors.push("workflows must be an object".to_owned());
            return;
        };
        let wf_field = obj.get("field").and_then(Value::as_str).unwrap_or("").trim();
        if wf_field.is_empty() {
            errors.push("workflows.field must be a non-empty string".to_owned());
        } else if has_form_fields && !leaf_names.contains(wf_field) {
            errors.push(format!("workflows.field references unknown field `{wf_field}`"));
        }
        let Some(transitions) = obj.get("transitions").and_then(Value::as_array) else {
            errors.push("workflows.transitions must be a non-empty array".to_owned());
            return;
        };
        if transitions.is_empty() {
            errors.push("workflows.transitions must be a non-empty array".to_owned());
            return;
        }
        for (idx, tr) in transitions.iter().enumerate() {
            let Some(tr_obj) = tr.as_object() else {
                errors.push(format!("workflows.transitions[{idx}] must be an object"));
                continue;
            };
            if tr_obj
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .is_empty()
            {
                errors.push(format!("workflows.transitions[{idx}].name must be a non-empty string"));
            }
            if tr_obj.get("to").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
                errors.push(format!("workflows.transitions[{idx}].to must be a non-empty string"));
            }
            let valid_from = tr_obj.get("from").and_then(Value::as_array).is_some_and(|arr| {
                !arr.is_empty() && arr.iter().all(|s| s.as_str().is_some_and(|v| !v.trim().is_empty()))
            });
            if !valid_from {
                errors.push(format!(
                    "workflows.transitions[{idx}].from must be a non-empty string array"
                ));
            }
        }
    }

    fn lint_upcast(upcast: &Value, errors: &mut Vec<String>) {
        let Some(rules) = upcast.as_array() else {
            errors.push("upcast must be an array".to_owned());
            return;
        };
        for (idx, rule) in rules.iter().enumerate() {
            let valid = rule
                .as_object()
                .and_then(|o| o.get("from_version"))
                .and_then(Value::as_i64)
                .is_some_and(|v| v >= 1);
            if !valid {
                errors.push(format!("upcast[{idx}].from_version must be an integer >= 1"));
            }
        }
    }

    fn scan_unsafe(value: &Value, path: &str, errors: &mut Vec<String>) {
        match value {
            Value::String(s) => {
                let lower = s.to_ascii_lowercase();
                if lower.contains("<script")
                    || lower.contains("javascript:")
                    || lower.contains("eval(")
                    || lower.contains("new function(")
                {
                    errors.push(format!("{path} contains forbidden executable pattern"));
                }
            }
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    Self::scan_unsafe(item, &format!("{path}[{i}]"), errors);
                }
            }
            Value::Object(map) => {
                for (k, v) in map {
                    Self::scan_unsafe(v, &format!("{path}.{k}"), errors);
                }
            }
            _ => {}
        }
    }
}

/// Orchestrates scanners, filters, and a [`SchemaDriver`] for compile-time and runtime schemas.
pub struct SchemaEngine {
    driver: Arc<dyn SchemaDriver>,
    scanners: Vec<(i32, Arc<dyn SchemaScanner>)>,
    filters: Vec<(i32, Arc<dyn SchemaFilter>)>,
}

impl SchemaEngine {
    pub fn new(driver: Arc<dyn SchemaDriver>) -> Self {
        Self {
            driver,
            scanners: Vec::new(),
            filters: Vec::new(),
        }
    }

    pub fn driver(&self) -> &Arc<dyn SchemaDriver> {
        &self.driver
    }

    pub fn register_scanner(&mut self, scanner: impl SchemaScanner + 'static, priority: i32) -> &mut Self {
        self.scanners.push((priority, Arc::new(scanner)));
        self
    }

    pub fn register_filter(&mut self, filter: impl SchemaFilter + 'static, priority: i32) -> &mut Self {
        self.filters.push((priority, Arc::new(filter)));
        self
    }

    /// Run every registered scanner in priority order, apply all filters, lint, and persist into
    /// the configured [`SchemaDriver`].
    pub async fn compile(&self, force: bool) -> Result<CompileReport> {
        let mut scanners = self.scanners.clone();
        scanners.sort_by_key(|(priority, _)| *priority);

        let mut filters = self.filters.clone();
        filters.sort_by_key(|(priority, _)| *priority);

        let mut report = CompileReport::default();

        for (_, scanner) in scanners {
            for (key, mut schema) in scanner.scan().await? {
                for (_, filter) in &filters {
                    schema = filter.apply(&key, schema);
                }
                SchemaLinter::lint(&key, &schema)?;
                let outcome = self.driver.put(&key, schema, "code", "published", force).await?;
                report.record(outcome);
            }
        }

        Ok(report)
    }

    /// Register a runtime schema (for example synthesized by AI or a visual builder) directly into
    /// the driver after linting.
    pub async fn register_schema(
        &self,
        key: &str,
        mut schema: Value,
        source: &str,
        status: &str,
    ) -> Result<PutOutcome> {
        let mut filters = self.filters.clone();
        filters.sort_by_key(|(priority, _)| *priority);
        for (_, filter) in &filters {
            schema = filter.apply(key, schema);
        }
        SchemaLinter::lint(key, &schema)?;

        self.driver.put(key, schema, source, status, true).await
    }

    pub async fn get(&self, key: &str, version: Option<u32>) -> Result<Option<SchemaRecord>> {
        self.driver.get(key, version).await
    }

    pub async fn all(&self, source: Option<&str>) -> Result<Vec<SchemaRecord>> {
        self.driver.all(source).await
    }

    pub async fn versions(&self, key: &str) -> Result<Vec<SchemaRecord>> {
        self.driver.versions(key).await
    }

    pub async fn publish(&self, key: &str, version: Option<u32>) -> Result<Option<PutOutcome>> {
        let Some(record) = self.driver.get(key, version).await? else {
            return Ok(None);
        };
        let outcome = self
            .register_schema(key, record.schema, &record.source, "published")
            .await?;
        Ok(Some(outcome))
    }

    pub async fn rollback(&self, key: &str, target_version: u32) -> Result<Option<PutOutcome>> {
        let Some(target) = self.driver.get(key, Some(target_version)).await? else {
            return Ok(None);
        };
        let outcome = self
            .register_schema(key, target.schema, &target.source, "published")
            .await?;
        Ok(Some(outcome))
    }

    pub async fn forget(&self, key: &str) -> Result<()> {
        self.driver.forget(key).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StaticScanner {
        items: Vec<(String, Value)>,
    }

    impl SchemaScanner for StaticScanner {
        fn name(&self) -> String {
            "static".to_owned()
        }

        fn scan(&self) -> EngineFuture<'_, Vec<(String, Value)>> {
            Box::pin(async move { Ok(self.items.clone()) })
        }
    }

    struct TagFilter;

    impl SchemaFilter for TagFilter {
        fn apply(&self, _key: &str, mut schema: Value) -> Value {
            if let Some(obj) = schema.as_object_mut() {
                obj.insert("filtered".to_owned(), Value::Bool(true));
            }
            schema
        }
    }

    #[tokio::test]
    async fn compiles_deduplicates_and_versions_schemas() {
        let driver = Arc::new(MemoryDriver::new());
        let mut engine = SchemaEngine::new(driver);
        engine.register_scanner(
            StaticScanner {
                items: vec![("admin.products".to_owned(), json!({"resource": {"slug": "products"}}))],
            },
            10,
        );

        assert!(engine.get("admin.products", None).await.unwrap().is_none());

        let first = engine.compile(false).await.unwrap();
        assert_eq!(first.created.len(), 1);
        assert_eq!(engine.get("admin.products", None).await.unwrap().unwrap().version, 1);

        // Unchanged compile does not bump version.
        let second = engine.compile(false).await.unwrap();
        assert_eq!(second.unchanged.len(), 1);
        assert_eq!(engine.get("admin.products", None).await.unwrap().unwrap().version, 1);

        // Adding a filter changes output -> v2, while v1 remains retrievable.
        engine.register_filter(TagFilter, 10);
        let third = engine.compile(false).await.unwrap();
        assert_eq!(third.updated.len(), 1);

        let v2 = engine.get("admin.products", None).await.unwrap().unwrap();
        assert_eq!(v2.version, 2);
        assert_eq!(v2.schema["filtered"], Value::Bool(true));

        let v1 = engine.get("admin.products", Some(1)).await.unwrap().unwrap();
        assert_eq!(v1.version, 1);
        assert!(v1.schema.get("filtered").is_none());
    }

    #[tokio::test]
    async fn protects_ai_schemas_unless_forced() {
        let driver = Arc::new(MemoryDriver::new());
        let mut engine = SchemaEngine::new(driver);
        engine.register_scanner(
            StaticScanner {
                items: vec![("admin.suppliers".to_owned(), json!({"from": "code"}))],
            },
            10,
        );

        engine
            .register_schema("admin.suppliers", json!({"from": "ai"}), "ai", "published")
            .await
            .unwrap();

        let skipped = engine.compile(false).await.unwrap();
        assert_eq!(skipped.skipped.len(), 1);
        assert_eq!(engine.get("admin.suppliers", None).await.unwrap().unwrap().source, "ai");

        let forced = engine.compile(true).await.unwrap();
        assert_eq!(forced.updated.len(), 1);
        let latest = engine.get("admin.suppliers", None).await.unwrap().unwrap();
        assert_eq!(latest.source, "code");
        assert_eq!(latest.version, 2);
    }

    #[tokio::test]
    async fn json_directory_scanner_loads_declarative_files() {
        let dir = std::env::temp_dir().join(format!("polypanel_json_scanner_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("supplier_eval.json"),
            r#"{"schema_key":"ops.supplier_eval","fields":[{"name":"score","type":"number"}]}"#,
        )
        .unwrap();

        let driver = Arc::new(MemoryDriver::new());
        let mut engine = SchemaEngine::new(driver);
        engine.register_scanner(JsonDirectoryScanner::new(&dir), 10);

        let report = engine.compile(false).await.unwrap();
        assert_eq!(report.created.len(), 1);
        let loaded = engine.get("ops.supplier_eval", None).await.unwrap().unwrap();
        assert_eq!(loaded.key, "ops.supplier_eval");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn schema_linter_rejects_invalid_and_unsafe_schemas() {
        let driver = Arc::new(MemoryDriver::new());
        let engine = SchemaEngine::new(driver);

        // Valid schema succeeds.
        engine
            .register_schema(
                "ops.valid",
                json!({
                    "form": {
                        "columns": 2,
                        "fields": [
                            {"name": "status", "kind": "select"},
                            {"name": "reason", "kind": "textarea", "visibleWhen": {"field": "status"}}
                        ]
                    }
                }),
                "builder",
                "published",
            )
            .await
            .unwrap();

        // Unsafe / duplicate / unknown kind / broken visibleWhen fails lint.
        let err = engine
            .register_schema(
                "ops.invalid",
                json!({
                    "form": {
                        "columns": 1,
                        "fields": [
                            {"name": "title", "kind": "text", "label": "<script>alert(1)</script>"},
                            {"name": "title", "kind": "text"},
                            {"name": "bad", "kind": "executable_widget"},
                            {"name": "orphan", "kind": "text", "visibleWhen": {"field": "missing"}}
                        ]
                    }
                }),
                "ai",
                "draft",
            )
            .await
            .unwrap_err();
        let message = err.to_string();
        assert!(message.contains("forbidden executable pattern"));
        assert!(message.contains("duplicates existing field"));
        assert!(message.contains("unsupported field kind"));
        assert!(message.contains("references unknown field"));
    }
}
