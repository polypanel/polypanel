//! Importing records from a CSV file.
//!
//! A table's [`Importer`] adds an Import button to the list page. The user uploads a CSV file and
//! matches each [`ImportColumn`] to one of the file's columns. PolyPanel stores the file, saves an
//! `imports` row, and queues an [`ImportRecords`] job. The job casts and validates each row,
//! creates or updates its record, and keeps the rows that failed in `failed_import_rows`. When it
//! finishes, the user gets a [database notification](crate::notifications) with the counts and a
//! link to download the failed rows as a CSV file.
//!
//! ```ignore
//! use laravel::validation::Rule;
//! use polypanel::prelude::*;
//!
//! Table::make().importer(
//!     Importer::make()
//!         .columns([
//!             ImportColumn::make("name").required().rules([Rule::max_length(255)]),
//!             ImportColumn::make("sku").required().guess(["code"]),
//!             ImportColumn::make("price").numeric().rules([Rule::min_value(0)]),
//!             ImportColumn::make("category_id").label("Category").relationship("categories", "name"),
//!         ])
//!         .update_existing("sku"),
//! )
//! ```

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use laravel::db::{Value as DbValue, Values, col};
use laravel::http::{Download, UploadedFile};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::validation::{InvalidInput, Rule, Rules, ValidRequest, Validate, ValidationError};
use serde_json::{Map, Value, json};

use crate::handlers;
use crate::notifications::{Notification, NotificationAction};
use crate::panel::{CurrentPanel, Panel, Panels};
use crate::params::Params;
use crate::record::{self, Record};
use crate::tables::Table;

/// The table that remembers each import.
const IMPORTS: &str = "imports";
/// The table that keeps the rows an import couldn't save.
const FAILED_ROWS: &str = "failed_import_rows";
/// Where uploaded files are kept until their import has run, on the default disk.
const DIRECTORY: &str = "polypanel-imports";
/// The largest file an import takes, in bytes.
const MAX_FILE_SIZE: u64 = 10 * 1024 * 1024;
/// How many rows the job saves between updates of the import's progress.
const CHUNK: usize = 100;

type BeforeSave = dyn Fn(&mut Map<String, Value>) + Send + Sync;

/// What a column's text is cast to before it's validated and saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cast {
    Text,
    Integer,
    Numeric,
    Boolean,
}

/// One column of the table that an import fills, matched to a column of the uploaded file.
#[derive(Clone)]
pub struct ImportColumn {
    name: String,
    label: Option<String>,
    required: bool,
    cast: Cast,
    rules: Vec<Rule>,
    guesses: Vec<String>,
    example: Option<String>,
    relationship: Option<(String, String)>,
}

impl fmt::Debug for ImportColumn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportColumn")
            .field("name", &self.name)
            .field("required", &self.required)
            .field("cast", &self.cast)
            .finish_non_exhaustive()
    }
}

impl ImportColumn {
    /// A column the import fills, by its name in the table.
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: None,
            required: false,
            cast: Cast::Text,
            rules: Vec::new(),
            guesses: Vec::new(),
            example: None,
            relationship: None,
        }
    }

    /// The name shown when matching the file's columns. Defaults to the name in words.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The file must have a column for it, and every row a value.
    #[must_use]
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// Read whole numbers.
    #[must_use]
    pub fn integer(mut self) -> Self {
        self.cast = Cast::Integer;
        self
    }

    /// Read numbers, such as `12.5` or `1,200`.
    #[must_use]
    pub fn numeric(mut self) -> Self {
        self.cast = Cast::Numeric;
        self
    }

    /// Read `yes`/`no`, `true`/`false`, `1`/`0`, `y`/`n`, and `on`/`off`.
    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.cast = Cast::Boolean;
        self
    }

    /// Validation rules for each row's value, such as `Rule::max_length(255)`.
    #[must_use]
    pub fn rules(mut self, rules: impl IntoIterator<Item = Rule>) -> Self {
        self.rules.extend(rules);
        self
    }

    /// More headers of the file that this column matches, besides its name and label.
    #[must_use]
    pub fn guess<S: Into<String>>(mut self, headers: impl IntoIterator<Item = S>) -> Self {
        self.guesses.extend(headers.into_iter().map(Into::into));
        self
    }

    /// A value for the example file.
    #[must_use]
    pub fn example(mut self, value: impl Into<String>) -> Self {
        self.example = Some(value.into());
        self
    }

    /// The file holds a related record's `title` column, as a category's name; the import saves
    /// its key.
    #[must_use]
    pub fn relationship(mut self, table: impl Into<String>, title: impl Into<String>) -> Self {
        self.relationship = Some((table.into(), title.into()));
        self.cast = Cast::Text;
        self
    }

    fn resolved_label(&self) -> String {
        self.label.clone().unwrap_or_else(|| crate::headline(&self.name))
    }

    /// The file's text for this column, cast, or the message saying why it can't be.
    fn cast(&self, text: &str) -> Result<Value, &'static str> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(Value::Null);
        }
        match self.cast {
            Cast::Text => Ok(Value::String(text.to_owned())),
            Cast::Integer => text
                .replace(',', "")
                .parse::<i64>()
                .map(Value::from)
                .map_err(|_| "The :label must be a whole number."),
            Cast::Numeric => text
                .replace(',', "")
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .map(|number| match number.as_f64() {
                    Some(float) if float.fract() == 0.0 && float.abs() < 9e15 => Value::from(float as i64),
                    _ => Value::Number(number),
                })
                .ok_or("The :label must be a number."),
            Cast::Boolean => match text.to_lowercase().as_str() {
                "1" | "true" | "yes" | "y" | "on" => Ok(Value::Bool(true)),
                "0" | "false" | "no" | "n" | "off" => Ok(Value::Bool(false)),
                _ => Err("The :label must be yes or no."),
            },
        }
    }
}

/// How a table imports records from a CSV file: its columns, and what to do with existing records.
#[derive(Clone, Default)]
pub struct Importer {
    columns: Vec<ImportColumn>,
    update_existing: Option<String>,
    max_rows: Option<usize>,
    before_save: Option<Arc<BeforeSave>>,
}

impl fmt::Debug for Importer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Importer")
            .field("columns", &self.columns)
            .field("update_existing", &self.update_existing)
            .field("max_rows", &self.max_rows)
            .finish_non_exhaustive()
    }
}

impl Importer {
    pub fn make() -> Self {
        Self::default()
    }

    /// The columns the import fills.
    #[must_use]
    pub fn columns(mut self, columns: impl IntoIterator<Item = ImportColumn>) -> Self {
        self.columns.extend(columns);
        self
    }

    /// Update the record whose `column` matches the row's, instead of creating another.
    #[must_use]
    pub fn update_existing(mut self, column: impl Into<String>) -> Self {
        self.update_existing = Some(column.into());
        self
    }

    /// Refuse files with more rows than this.
    #[must_use]
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = Some(rows);
        self
    }

    /// Change each row's values after they're validated and before they're saved.
    #[must_use]
    pub fn before_save(mut self, hook: impl Fn(&mut Map<String, Value>) + Send + Sync + 'static) -> Self {
        self.before_save = Some(Arc::new(hook));
        self
    }

    pub(crate) fn to_json(&self) -> Value {
        json!({
            "columns": self
                .columns
                .iter()
                .map(|column| json!({
                    "name": column.name,
                    "label": column.resolved_label(),
                    "required": column.required,
                    "guesses": column.guesses,
                }))
                .collect::<Vec<_>>(),
            "maxRows": self.max_rows,
        })
    }
}

/// Read CSV text into rows of fields, leaving out blank lines. Quoted fields may hold commas,
/// quotes (doubled), and line breaks.
pub(crate) fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        if quoted {
            match character {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                _ => field.push(character),
            }
            continue;
        }
        match character {
            '"' if field.is_empty() => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(character),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.retain(|row| row.iter().any(|field| !field.trim().is_empty()));
    rows
}

/// The multipart body of an import: the file, and the file's header for each column, as JSON.
#[derive(serde::Deserialize, Validate)]
#[validate(anyone)]
pub struct ImportInput {
    #[validate(required)]
    file: UploadedFile,
    #[serde(default)]
    columns: Option<String>,
}

fn import_of(panel: &Panel, slug: &str) -> laravel::Result<(Arc<dyn crate::Resource>, Importer)> {
    let resource = handlers::find(panel, slug)?;
    let importer = resource.table(Table::make()).importer.or_abort(404)?;
    Ok((resource, importer))
}

/// `POST /{panel}/{resource}/import`: check the file and the columns, store the file, and queue
/// the import.
pub async fn store(
    panel: CurrentPanel,
    Params(slug): Params<String>,
    input: ValidRequest<ImportInput>,
) -> laravel::Result<Redirect> {
    let (resource, importer) = import_of(&panel, &slug)?;
    let request = input.request();
    let viewer = panel.viewer(request).await?;
    handlers::deny(resource.can_create(&viewer))?;
    let say = |text: &str, params: &[(&str, &str)]| panel.translate(viewer.locale(), text, params);
    let refuse = |field: String, message: String| -> laravel::Error {
        let mut errors = InvalidInput::new();
        errors.add(field, message);
        errors.into()
    };

    let file = &input.file;
    let csv = file.client_name().to_lowercase();
    if !(csv.ends_with(".csv") || csv.ends_with(".txt")) {
        return Err(refuse("file".into(), say("The file must be a CSV file.", &[])));
    }
    if file.size() > MAX_FILE_SIZE {
        return Err(refuse(
            "file".into(),
            say("The file may not be larger than 10 MB.", &[]),
        ));
    }
    let bytes = file.bytes().await?;
    let rows = parse_csv(&String::from_utf8_lossy(&bytes));
    let Some((header, records)) = rows.split_first() else {
        return Err(refuse("file".into(), say("The file has no rows.", &[])));
    };
    if records.is_empty() {
        return Err(refuse("file".into(), say("The file has no rows.", &[])));
    }
    if let Some(max) = importer.max_rows
        && records.len() > max
    {
        return Err(refuse(
            "file".into(),
            say("The file has more than :max rows.", &[("max", &max.to_string())]),
        ));
    }

    // Each column's header, kept only when the file has it.
    let submitted: HashMap<String, String> = input
        .columns
        .as_deref()
        .and_then(|columns| serde_json::from_str(columns).ok())
        .unwrap_or_default();
    let mut columns = Map::new();
    let mut errors = InvalidInput::new();
    for column in &importer.columns {
        let mapped = submitted.get(&column.name).filter(|chosen| {
            header
                .iter()
                .any(|name| name.trim() == chosen.trim() && !chosen.trim().is_empty())
        });
        match mapped {
            Some(chosen) => {
                columns.insert(column.name.clone(), Value::String(chosen.trim().to_owned()));
            }
            None if column.required => {
                let label = say(&column.resolved_label(), &[]);
                errors.add(
                    format!("columns.{}", column.name),
                    say("Choose the column for :label.", &[("label", &label)]),
                );
            }
            None => {}
        }
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }
    if columns.is_empty() {
        return Err(refuse("file".into(), say("Choose at least one column to import.", &[])));
    }

    let path = file
        .store_as(DIRECTORY, format!("{}.csv", laravel::str::uuid()))
        .await?;
    let user = viewer
        .id()
        .and_then(record::key_value)
        .unwrap_or(DbValue::BigInteger(None));
    let id = record::table(IMPORTS)
        .insert_get_id(
            Values::new()
                .set("user_id", user)
                .set("resource", slug.as_str())
                .set("file_name", file.client_name())
                .set("file_path", path)
                .set("columns", Value::Object(columns).to_string())
                .set("total_rows", records.len() as i64)
                .set("processed_rows", 0_i64)
                .set("successful_rows", 0_i64)
                .set("created_at", record::now())
                .set("updated_at", record::now()),
            "id",
        )
        .await?;
    let job = ImportRecords {
        import: id,
        panel: panel.id().to_owned(),
    };
    crate::tenancy::on_landlord(async { job.dispatch().await }).await?;

    handlers::notify(say(
        "Your import has started. You'll get a notification when it's done.",
        &[],
    ))?;
    Ok(Redirect::to(panel.url(&[&slug])))
}

/// The queued job that imports the rows of an uploaded file.
#[derive(Queueable)]
pub struct ImportRecords {
    /// The key of the `imports` row.
    pub import: i64,
    /// The id of the panel it was asked for in.
    #[serde(default)]
    pub panel: String,
}

#[job(name = "polypanel.import")]
impl ImportRecords {
    async fn handle(self, panels: Inject<Panels>) -> laravel::Result<()> {
        // Jobs queued before panels had ids carry none: theirs is the first panel.
        let panel = panels.get(&self.panel).or_else(|| panels.all().first()).or_abort(404)?;
        crate::tenancy::in_job(panel, run(panel, self.import)).await
    }
}

/// One of the file's columns that the import reads, for one of the importer's columns.
struct Mapped<'a> {
    column: &'a ImportColumn,
    header: String,
    index: usize,
}

async fn run(panel: &Panel, id: i64) -> laravel::Result<()> {
    let Some(Record(import)) = record::table(IMPORTS)
        .filter(col("id").eq(id))
        .first::<Record>()
        .await?
    else {
        return Ok(());
    };
    if !import.get("completed_at").is_none_or(Value::is_null) {
        return Ok(());
    }
    let slug = import["resource"].as_str().unwrap_or_default().to_owned();
    let (resource, importer) = import_of(panel, &slug)?;
    let chosen: Map<String, Value> = import["columns"]
        .as_str()
        .and_then(|columns| serde_json::from_str(columns).ok())
        .unwrap_or_default();
    let path = import["file_path"].as_str().unwrap_or_default().to_owned();
    let contents = laravel::storage::get_with_limit(&path, MAX_FILE_SIZE).await?;
    let rows = parse_csv(&String::from_utf8_lossy(&contents));
    let (header, records) = rows
        .split_first()
        .map_or((&[][..], &[][..]), |(header, rest)| (header.as_slice(), rest));
    let mapped: Vec<Mapped> = importer
        .columns
        .iter()
        .filter_map(|column| {
            let chosen = chosen.get(&column.name)?.as_str()?;
            let index = header.iter().position(|name| name.trim() == chosen)?;
            Some(Mapped {
                column,
                header: chosen.to_owned(),
                index,
            })
        })
        .collect();

    let (mut processed, mut successful) = (0_i64, 0_i64);
    for row in records {
        match import_row(resource.as_ref(), &importer, &mapped, row).await? {
            Ok(()) => successful += 1,
            Err(message) => {
                let data: Map<String, Value> = mapped
                    .iter()
                    .map(|mapped| {
                        (
                            mapped.header.clone(),
                            Value::String(row.get(mapped.index).cloned().unwrap_or_default()),
                        )
                    })
                    .collect();
                record::table(FAILED_ROWS)
                    .insert(
                        Values::new()
                            .set("import_id", id)
                            .set("data", Value::Object(data).to_string())
                            .set("validation_error", message)
                            .set("created_at", record::now())
                            .set("updated_at", record::now()),
                    )
                    .await?;
            }
        }
        processed += 1;
        if processed % CHUNK as i64 == 0 {
            progress(id, processed, successful).await?;
        }
    }
    record::table(IMPORTS)
        .filter(col("id").eq(id))
        .update(
            Values::new()
                .set("processed_rows", processed)
                .set("successful_rows", successful)
                .set("completed_at", record::now())
                .set("updated_at", record::now()),
        )
        .await?;
    laravel::storage::delete(&path).await?;

    let user = import.get("user_id").filter(|user| !user.is_null());
    if let Some(user) = user.filter(|_| panel.has_database_notifications()) {
        let failed = processed - successful;
        let notification = Notification::make().title("Import completed").params([
            ("count", Value::from(processed)),
            ("total", Value::from(processed)),
            ("successful", Value::from(successful)),
            ("failed", Value::from(failed)),
        ]);
        let notification = match (failed, successful) {
            (0, _) => notification.success().body("All :count rows were imported."),
            (_, 0) => notification.danger().body("None of the :total rows were imported."),
            _ => notification
                .warning()
                .body(":successful of :total rows were imported; :failed failed."),
        };
        let mut actions = vec![
            NotificationAction::make("view")
                .label("View records")
                .url(panel.url(&[&slug]))
                .mark_as_read(),
        ];
        if failed > 0 {
            actions.push(
                NotificationAction::make("failed-rows")
                    .label("Download failed rows")
                    .url(panel.url(&["imports", &id.to_string(), "failed-rows"]))
                    .open_url_in_new_tab(),
            );
        }
        notification.actions(actions).send_to(user.clone()).await?;
    }
    Ok(())
}

async fn progress(id: i64, processed: i64, successful: i64) -> laravel::Result<()> {
    record::table(IMPORTS)
        .filter(col("id").eq(id))
        .update(
            Values::new()
                .set("processed_rows", processed)
                .set("successful_rows", successful)
                .set("updated_at", record::now()),
        )
        .await?;
    Ok(())
}

/// Cast, validate, and save one row. The inner error says why the row wasn't saved.
async fn import_row(
    resource: &dyn crate::Resource,
    importer: &Importer,
    mapped: &[Mapped<'_>],
    row: &[String],
) -> laravel::Result<Result<(), String>> {
    let mut values = Map::new();
    let mut messages = Vec::new();
    for Mapped { column, index, .. } in mapped {
        let text = row.get(*index).map_or("", String::as_str);
        match column.cast(text) {
            Ok(value) => {
                values.insert(column.name.clone(), value);
            }
            Err(message) => messages.push(message.replace(":label", &column.resolved_label())),
        }
    }
    if !messages.is_empty() {
        return Ok(Err(messages.join(" ")));
    }

    let mut rules = Rules::new();
    for Mapped { column, .. } in mapped {
        let mut list = column.rules.clone();
        if column.required {
            list.insert(0, Rule::required());
        }
        rules = rules
            .field(column.name.clone(), list)
            .label(column.name.clone(), column.resolved_label());
        if !column.required {
            rules = rules.nullable(column.name.clone());
        }
    }
    match rules.validate(&values).await {
        Ok(()) => {}
        Err(ValidationError::Invalid(errors)) => {
            let messages: Vec<&str> = errors.errors().values().flatten().map(String::as_str).collect();
            return Ok(Err(messages.join(" ")));
        }
        Err(ValidationError::Failed(error)) => return Err(error),
    }

    for Mapped { column, .. } in mapped {
        let Some((table, title)) = &column.relationship else {
            continue;
        };
        let Some(Value::String(text)) = values.get(&column.name) else {
            continue;
        };
        let related = record::table(table)
            .filter(col(title.as_str()).eq(text.clone()))
            .first::<Record>()
            .await?;
        match related.and_then(|Record(related)| related.get("id").cloned()) {
            Some(key) => {
                values.insert(column.name.clone(), key);
            }
            None => {
                return Ok(Err(
                    "The selected :label is invalid.".replace(":label", &column.resolved_label())
                ));
            }
        }
    }
    if let Some(hook) = &importer.before_save {
        hook(&mut values);
    }

    let mut row = Values::new();
    for (name, value) in &values {
        row = row.set(name.as_str(), record::cast(value));
    }
    let existing = match importer.update_existing.as_deref().and_then(|key| {
        values
            .get(key)
            .filter(|value| !value.is_null())
            .map(|value| (key, value))
    }) {
        Some((key, value)) => {
            let query = record::table(resource.model_table()).filter(col(key).eq(record::cast(value)));
            query.clone().exists().await?.then_some(query)
        }
        None => None,
    };
    let saved = match existing {
        Some(query) => {
            if resource.timestamps() {
                row = row.set("updated_at", record::now());
            }
            query.update(row).await.map(drop)
        }
        None => {
            if resource.timestamps() {
                row = row.set("created_at", record::now()).set("updated_at", record::now());
            }
            record::table(resource.model_table())
                .insert(crate::tenancy::owned(row, resource.model_table()))
                .await
                .map(drop)
        }
    };
    Ok(saved.map_err(|_| "The row couldn't be saved.".to_owned()))
}

/// `GET /{panel}/imports/{import}/failed-rows`: the rows an import couldn't save, as a CSV file
/// with the reason in its last column. Only the user who ran the import can download them.
pub async fn failed_rows(panel: CurrentPanel, Params(id): Params<i64>, request: Request) -> laravel::Result<Download> {
    let viewer = panel.viewer(&request).await?;
    let Record(import) = record::table(IMPORTS)
        .filter(col("id").eq(id))
        .first::<Record>()
        .await?
        .or_abort(404)?;
    let owner = import.get("user_id").map(Value::to_string);
    if viewer.is_guest() || owner != viewer.id().map(Value::to_string) {
        return Err(laravel::abort(404));
    }
    let slug = import["resource"].as_str().unwrap_or_default();
    let chosen: Map<String, Value> = import["columns"]
        .as_str()
        .and_then(|columns| serde_json::from_str(columns).ok())
        .unwrap_or_default();
    // The file's headers, in the importer's order.
    let headers: Vec<String> = match import_of(&panel, slug) {
        Ok((_, importer)) => importer
            .columns
            .iter()
            .filter_map(|column| chosen.get(&column.name)?.as_str().map(str::to_owned))
            .collect(),
        Err(_) => chosen.values().filter_map(Value::as_str).map(str::to_owned).collect(),
    };

    let rows = record::table(FAILED_ROWS)
        .filter(col("import_id").eq(id))
        .order_by(col("id"))
        .get::<Record>()
        .await?;
    let error = panel.translate(viewer.locale(), "Error", &[]);
    let mut csv = String::new();
    let mut line: Vec<String> = headers.iter().map(|header| handlers::csv_field(header)).collect();
    line.push(handlers::csv_field(&error));
    csv.push_str(&line.join(","));
    csv.push_str("\r\n");
    for Record(row) in rows {
        let data: Map<String, Value> = row["data"]
            .as_str()
            .and_then(|data| serde_json::from_str(data).ok())
            .unwrap_or_default();
        let mut line: Vec<String> = headers
            .iter()
            .map(|header| handlers::csv_field(data.get(header).and_then(Value::as_str).unwrap_or_default()))
            .collect();
        line.push(handlers::csv_field(
            row["validation_error"].as_str().unwrap_or_default(),
        ));
        csv.push_str(&line.join(","));
        csv.push_str("\r\n");
    }
    Ok(Download::new(format!("{slug}-import-{id}-failed-rows.csv"), csv).content_type("text/csv; charset=utf-8"))
}

/// `GET /{panel}/{resource}/import/example`: a CSV file with the importer's columns, and a row of
/// their examples.
pub async fn example(panel: CurrentPanel, Params(slug): Params<String>, request: Request) -> laravel::Result<Download> {
    let (resource, importer) = import_of(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    handlers::deny(resource.can_create(&viewer))?;
    let header: Vec<String> = importer
        .columns
        .iter()
        .map(|column| handlers::csv_field(&column.resolved_label()))
        .collect();
    let mut csv = header.join(",");
    csv.push_str("\r\n");
    if importer.columns.iter().any(|column| column.example.is_some()) {
        let example: Vec<String> = importer
            .columns
            .iter()
            .map(|column| handlers::csv_field(column.example.as_deref().unwrap_or_default()))
            .collect();
        csv.push_str(&example.join(","));
        csv.push_str("\r\n");
    }
    Ok(Download::new(format!("{slug}-example.csv"), csv).content_type("text/csv; charset=utf-8"))
}

/// The migration `polypanel:imports-table` writes.
pub(crate) const MIGRATION: &str = r#"use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("imports", |table| {
            table.id();
            table.big_integer("user_id").nullable();
            table.string("resource");
            table.string("file_name");
            table.string("file_path");
            table.text("columns");
            table.integer("total_rows");
            table.integer("processed_rows").default(0);
            table.integer("successful_rows").default(0);
            table.timestamp("completed_at").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("failed_import_rows", |table| {
            table.id();
            table.big_integer("import_id").index();
            table.text("data");
            table.text("validation_error");
            table.timestamps();
        })
        .await
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_text_is_read_into_rows() {
        let text = "\u{feff}name,note\r\n\"Desk, oak\",\"Say \"\"hi\"\"\"\n\nLamp,\"two\nlines\"\nChair,";
        assert_eq!(
            parse_csv(text),
            vec![
                vec!["name".to_owned(), "note".to_owned()],
                vec!["Desk, oak".to_owned(), "Say \"hi\"".to_owned()],
                vec!["Lamp".to_owned(), "two\nlines".to_owned()],
                vec!["Chair".to_owned(), String::new()],
            ]
        );
    }

    #[test]
    fn values_are_cast_by_kind() {
        let price = ImportColumn::make("price").numeric();
        assert_eq!(price.cast("1,200"), Ok(json!(1200)));
        assert_eq!(price.cast(" 12.5 "), Ok(json!(12.5)));
        assert_eq!(price.cast(""), Ok(Value::Null));
        assert!(price.cast("cheap").is_err());
        let stock = ImportColumn::make("stock").integer();
        assert_eq!(stock.cast("7"), Ok(json!(7)));
        assert!(stock.cast("7.5").is_err());
        let active = ImportColumn::make("is_active").boolean();
        assert_eq!(active.cast("Yes"), Ok(json!(true)));
        assert_eq!(active.cast("0"), Ok(json!(false)));
        assert!(active.cast("maybe").is_err());
    }
}
