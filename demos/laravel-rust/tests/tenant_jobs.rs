//! Queued imports and exports of a multi-database panel, run by a separate queue worker.

use app::models::User;
use laravel::config::database::ConnectionConfig;
use laravel::db::{Values, col};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::PolyPanelServiceProvider;
use polypanel::prelude::*;
use polypanel::record::Record;
use serde_json::{Map, Value};

struct ProjectResource;

impl Resource for ProjectResource {
    fn model_table(&self) -> &str {
        "projects"
    }

    fn form(&self, form: Form) -> Form {
        form.schema([TextInput::make("title").required()])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([TextColumn::make("title").sortable()])
            .exportable()
            .queue_exports_over(1)
            .importer(Importer::make().columns([ImportColumn::make("title").required()]))
    }
}

/// An application whose jobs wait in the landlord's `jobs` table for a worker.
fn queued_app() -> Application {
    let panel = Panel::make()
        .id("multi")
        .path("/multi")
        .login::<User>()
        .database_notifications()
        .tenant(Tenancy::make("tenant_dbs").multi_database_url_column("database"))
        .resource(ProjectResource)
        .build();

    app::testing::configure()
        .with_envs([("QUEUE_CONNECTION", "database")])
        .with_providers(|providers| {
            providers.add(PolyPanelServiceProvider::new(panel));
        })
        .create()
}

/// Create the tenants `alpha` and `beta`, each with an empty database of its own.
async fn create_tenants(user: &User) {
    let landlord = laravel::db::default_connection().unwrap();
    landlord
        .schema()
        .create("tenant_dbs", |table| {
            table.id();
            table.string("slug").unique();
            table.string("name");
            table.string("database");
        })
        .await
        .unwrap();
    landlord
        .schema()
        .create("tenant_db_user", |table| {
            table.big_integer("tenant_db_id");
            table.big_integer("user_id");
        })
        .await
        .unwrap();

    let directory = std::env::temp_dir().join(format!("polypanel_tenant_jobs_{}", laravel::str::uuid()));
    std::fs::create_dir_all(&directory).unwrap();
    for slug in ["alpha", "beta"] {
        let url = format!(
            "sqlite://{}?mode=rwc",
            directory.join(format!("{slug}.sqlite")).display()
        );
        let id = laravel::db::table("tenant_dbs")
            .insert_get_id(
                Values::new()
                    .set("slug", slug)
                    .set("name", slug)
                    .set("database", url.as_str()),
                "id",
            )
            .await
            .unwrap();
        laravel::db::table("tenant_db_user")
            .insert(Values::new().set("tenant_db_id", id).set("user_id", user.id))
            .await
            .unwrap();
        laravel::db::manager().add_connection(connection(slug), ConnectionConfig::new(url));
        laravel::db::using_connection(connection(slug), create_tenant_tables()).await;
    }
}

/// The tables a tenant's database needs: none for jobs, which belong to the landlord.
async fn create_tenant_tables() {
    let connection = laravel::db::default_connection().unwrap();
    connection
        .schema()
        .create("projects", |table| {
            table.id();
            table.string("title");
            table.timestamps();
        })
        .await
        .unwrap();
    connection
        .schema()
        .create("notifications", |table| {
            table.uuid("id").primary();
            table.string("type");
            table.morphs("notifiable");
            table.text("data");
            table.timestamp("read_at").nullable();
            table.timestamps();
        })
        .await
        .unwrap();
    connection
        .schema()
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
        .unwrap();
    connection
        .schema()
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
        .await
        .unwrap();
    connection
        .schema()
        .create("failed_import_rows", |table| {
            table.id();
            table.big_integer("import_id").index();
            table.text("data");
            table.text("validation_error");
            table.timestamps();
        })
        .await
        .unwrap();
}

fn connection(slug: &str) -> String {
    format!("polypanel_tenant_{slug}")
}

/// The rows of `table` in the tenant's database.
async fn rows(slug: &str, table: &str) -> Vec<Map<String, Value>> {
    laravel::db::using_connection(connection(slug), async {
        laravel::db::table(table.to_owned())
            .order_by(col("id"))
            .get::<Record>()
            .await
            .unwrap()
            .into_iter()
            .map(|row| row.0)
            .collect()
    })
    .await
}

async fn add_projects(slug: &str, titles: &[&str]) {
    laravel::db::using_connection(connection(slug), async {
        for title in titles {
            laravel::db::table("projects")
                .insert(Values::new().set("title", *title))
                .await
                .unwrap();
        }
    })
    .await;
}

async fn jobs() -> u64 {
    laravel::db::table("jobs").count().await.unwrap()
}

#[laravel::test(app = queued_app)]
async fn a_worker_exports_the_tenants_own_database(app: Application) {
    laravel::storage::fake("local").unwrap();
    let user = create!(User::factory() { email: "member@example.com" }).await.unwrap();
    create_tenants(&user).await;
    add_projects("alpha", &["Alpha one", "Alpha two"]).await;
    add_projects("beta", &["Beta one", "Beta two", "Beta three"]).await;

    for slug in ["alpha", "beta"] {
        app.get(format!("/multi/{slug}/projects/export?sort=title"))
            .acting_as(&user)
            .header("Referer", format!("/multi/{slug}/projects"))
            .await
            .assert_redirect_to(format!("/multi/{slug}/projects"));
    }
    assert_eq!(jobs().await, 2);
    app.command("queue:work --stop-when-empty").await.assert_successful();
    assert_eq!(jobs().await, 0);

    for (slug, expected) in [
        ("alpha", vec!["Alpha one", "Alpha two"]),
        ("beta", vec!["Beta one", "Beta three", "Beta two"]),
    ] {
        let export = &rows(slug, "exports").await[0];
        assert!(!export["completed_at"].is_null(), "{slug}: {export:?}");
        let file = laravel::storage::get(export["file_path"].as_str().unwrap())
            .await
            .unwrap();
        let file = String::from_utf8(file.to_vec()).unwrap();
        assert_eq!(file.lines().skip(1).collect::<Vec<_>>(), expected);

        // The notification waits in the tenant's panel, and links to a download there.
        let list = app
            .get(format!("/multi/{slug}/notifications"))
            .acting_as(&user)
            .await
            .json();
        let url = list["notifications"][0]["actions"][0]["url"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(url, format!("/multi/{slug}/exports/{}/download", export["id"]));
        assert_eq!(app.get(&url).acting_as(&user).await.text(), file);
    }
}

#[laravel::test(app = queued_app)]
async fn a_worker_imports_into_the_tenants_own_database(app: Application) {
    laravel::storage::fake("local").unwrap();
    let user = create!(User::factory() { email: "member@example.com" }).await.unwrap();
    create_tenants(&user).await;

    app.post("/multi/beta/projects/import")
        .acting_as(&user)
        .attach(
            "file",
            Attachment::from_data(b"title\nFirst\n\"\"\nSecond\n".to_vec(), "projects.csv"),
        )
        .form([("columns", r#"{"title":"title"}"#)])
        .await
        .assert_redirect_to("/multi/beta/projects");
    assert_eq!(jobs().await, 1);
    app.command("queue:work --stop-when-empty").await.assert_successful();

    let titles: Vec<Value> = rows("beta", "projects")
        .await
        .into_iter()
        .map(|row| row["title"].clone())
        .collect();
    assert_eq!(titles, ["First", "Second"]);
    let import = &rows("beta", "imports").await[0];
    assert_eq!(import["successful_rows"], 2);
    assert!(!import["completed_at"].is_null());
    assert!(rows("alpha", "projects").await.is_empty());
}
