//! Queued exports, for tables too large to export while the user waits.
//!
//! A table with [`queue_exports_over(rows)`](crate::tables::Table::queue_exports_over) exports
//! more rows than that in an [`ExportRecords`] job. The job writes the CSV file a chunk of rows
//! at a time to the default disk, and sends the user a
//! [database notification](crate::notifications) with a link to download it. Only that user can
//! download the file.

use laravel::db::{Values, col};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::storage::FileResponse;
use serde_json::{Value, json};

use crate::auth::Viewer;
use crate::handlers::{self, ListQuery};
use crate::notifications::{Notification, NotificationAction};
use crate::panel::{CurrentPanel, Panel, Panels};
use crate::params::Params;
use crate::record::{self, Record};
use crate::tables::Table;

/// The table that remembers each queued export.
const EXPORTS: &str = "exports";
/// Where finished files are kept, on the default disk.
const DIRECTORY: &str = "polypanel-exports";
/// How many rows the job reads at a time.
const CHUNK: u64 = 500;

/// Save an `exports` row for the list `query` and queue its job.
pub(crate) async fn queue(
    panel: &Panel,
    slug: &str,
    viewer: &Viewer,
    query: &ListQuery,
    total: u64,
) -> laravel::Result<()> {
    let user = viewer
        .id()
        .and_then(record::key_value)
        .unwrap_or(laravel::db::Value::BigInteger(None));
    let saved = json!({ "query": query, "ids": query.ids });
    let id = record::table(EXPORTS)
        .insert_get_id(
            Values::new()
                .set("user_id", user)
                .set("resource", slug)
                .set("query", saved.to_string())
                .set("total_rows", total as i64)
                .set("processed_rows", 0_i64)
                .set("created_at", record::now())
                .set("updated_at", record::now()),
            "id",
        )
        .await?;
    let job = ExportRecords {
        export: id,
        panel: panel.id().to_owned(),
    };
    crate::tenancy::on_landlord(async { job.dispatch().await }).await?;
    handlers::notify(panel.translate(
        viewer.locale(),
        "Your export has started. You'll get a notification when it's ready to download.",
        &[],
    ))
}

/// `POST /{panel}/{resource}/export`: queue an export of the rows the list shows, or of the
/// selected ones, whatever their number.
pub async fn store(
    panel: CurrentPanel,
    Params(slug): Params<String>,
    Query(query): Query<ListQuery>,
    request: Request,
) -> laravel::Result<Redirect> {
    let resource = handlers::find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    handlers::deny(resource.can_view_any(&viewer))?;
    let table = resource.table(Table::make());
    handlers::deny(table.queue_exports_over.is_some())?;
    let total = handlers::export_query(resource.as_ref(), &table, &query)
        .count()
        .await?;
    queue(&panel, &slug, &viewer, &query, total).await?;
    Ok(Redirect::back())
}

/// The queued job that writes an export's file.
#[derive(Queueable)]
pub struct ExportRecords {
    /// The key of the `exports` row.
    pub export: i64,
    /// The id of the panel it was asked for in.
    #[serde(default)]
    pub panel: String,
}

#[job(name = "polypanel.export")]
impl ExportRecords {
    async fn handle(self, panels: Inject<Panels>) -> laravel::Result<()> {
        // Jobs queued before panels had ids carry none: theirs is the first panel.
        let panel = panels.get(&self.panel).or_else(|| panels.all().first()).or_abort(404)?;
        crate::tenancy::in_job(panel, run(panel, self.export)).await
    }
}

async fn run(panel: &Panel, id: i64) -> laravel::Result<()> {
    let Some(Record(export)) = record::table(EXPORTS)
        .filter(col("id").eq(id))
        .first::<Record>()
        .await?
    else {
        return Ok(());
    };
    if !export.get("completed_at").is_none_or(Value::is_null) {
        return Ok(());
    }
    let slug = export["resource"].as_str().unwrap_or_default().to_owned();
    let resource = handlers::find(panel, &slug)?;
    let table = resource.table(Table::make());
    let saved: Value = export["query"]
        .as_str()
        .and_then(|saved| serde_json::from_str(saved).ok())
        .unwrap_or_default();
    let mut query: ListQuery = serde_json::from_value(saved["query"].clone())
        .map_err(|error| laravel::Error::msg(format!("the export's query can't be read: {error}")))?;
    query.ids = saved["ids"].as_str().map(str::to_owned);

    let columns = handlers::export_columns(&table);
    let mut csv = handlers::csv_header(&columns);
    let mut processed: u64 = 0;
    loop {
        let rows = handlers::export_query(resource.as_ref(), &table, &query)
            .offset(processed)
            .limit(CHUNK)
            .get::<Record>()
            .await?;
        let count = rows.len() as u64;
        for row in rows {
            csv.push_str(&handlers::csv_line(&columns, row));
        }
        processed += count;
        if count < CHUNK {
            break;
        }
        record::table(EXPORTS)
            .filter(col("id").eq(id))
            .update(
                Values::new()
                    .set("processed_rows", processed as i64)
                    .set("updated_at", record::now()),
            )
            .await?;
    }

    let path = format!("{DIRECTORY}/{}.csv", laravel::str::uuid());
    laravel::storage::put(&path, csv).await?;
    let file_name = format!("{slug}-{}.csv", laravel::now().strftime("%Y-%m-%d"));
    record::table(EXPORTS)
        .filter(col("id").eq(id))
        .update(
            Values::new()
                .set("file_path", path)
                .set("file_name", file_name)
                .set("processed_rows", processed as i64)
                .set("completed_at", record::now())
                .set("updated_at", record::now()),
        )
        .await?;

    if let Some(user) = export.get("user_id").filter(|user| !user.is_null())
        && panel.has_database_notifications()
    {
        Notification::make()
            .title("Export completed")
            .body("Your export of :count rows is ready.")
            .params([("count", processed)])
            .success()
            .actions([NotificationAction::make("download")
                .label("Download")
                .url(panel.url(&["exports", &id.to_string(), "download"]))
                .open_url_in_new_tab()
                .mark_as_read()])
            .send_to(user.clone())
            .await?;
    }
    Ok(())
}

/// `GET /{panel}/exports/{export}/download`: a finished export's file, for the user who asked for
/// it.
pub async fn download(panel: CurrentPanel, Params(id): Params<i64>, request: Request) -> laravel::Result<FileResponse> {
    let viewer = panel.viewer(&request).await?;
    let Record(export) = record::table(EXPORTS)
        .filter(col("id").eq(id))
        .first::<Record>()
        .await?
        .or_abort(404)?;
    let owner = export.get("user_id").map(Value::to_string);
    if viewer.is_guest() || owner != viewer.id().map(Value::to_string) {
        return Err(laravel::abort(404));
    }
    let path = export.get("file_path").and_then(Value::as_str).or_abort(404)?;
    let name = export.get("file_name").and_then(Value::as_str).unwrap_or("export.csv");
    Ok(laravel::storage::download(path)?.name(name))
}

/// The migration `polypanel:exports-table` writes.
pub(crate) const MIGRATION: &str = r#"use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("exports", |table| {
            table.id();
            table.big_integer("user_id").nullable();
            table.string("resource");
            table.text("query");
            table.string("file_name").nullable();
            table.string("file_path").nullable();
            table.integer("total_rows");
            table.integer("processed_rows").default(0);
            table.timestamp("completed_at").nullable();
            table.timestamps();
        })
        .await
}
"#;
