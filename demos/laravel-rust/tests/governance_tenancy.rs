//! Integration tests for Stage M5 in Rust:
//! - Single-Database Multi-Tenancy (`Tenancy::single_database`) across traditional resources,
//!   `polypanel_schemas`, `dynamic_records`, and `dynamic_record_revisions`.
//! - Multi-Database Multi-Tenancy (`Tenancy::multi_database_url_column`) switching task-locally
//!   to dedicated physical SQLite database files per tenant while keeping `users` + tenant tables
//!   on the central landlord database, and restoring the landlord connection after every request.
//! - Field-Level RBAC (`permissions: { view, edit }`) across forms, tables, infolists, records,
//!   writes, revisions, and RBAC-safe revision restores.
//! - Immutable transactional `dynamic_record_revisions` audit trail.

use app::models::User;
use laravel::config::database::ConnectionConfig;
use laravel::db::{Values, col};
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::PolyPanelServiceProvider;
use polypanel::prelude::*;
use polypanel::record::Record;
use serde_json::Value;

struct ProjectResource;

impl Resource for ProjectResource {
    fn model_table(&self) -> &str {
        "branch_projects"
    }

    fn slug(&self) -> String {
        "projects".to_owned()
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("title")
    }

    fn form(&self, form: Form) -> Form {
        form.schema([TextInput::make("title").required()])
    }

    fn table(&self, table: Table) -> Table {
        table.columns([TextColumn::make("title").searchable().sortable()])
    }
}

fn roles_for_viewer(viewer: &Viewer) -> Vec<String> {
    match viewer.email() {
        Some(e) if e.starts_with("admin") => vec!["admin".to_owned()],
        Some(e) if e.starts_with("hr") => vec!["hr".to_owned()],
        _ => vec!["staff".to_owned()],
    }
}

fn governance_app() -> Application {
    let admin_panel = Panel::make()
        .id("gov")
        .path("/gov")
        .brand_name("Governance Admin")
        .login::<User>()
        .dynamic_modules(true)
        .builder(true)
        .resolve_roles(roles_for_viewer)
        .build();

    let single_panel = Panel::make()
        .id("single")
        .path("/single")
        .brand_name("Single-DB Workspace")
        .login::<User>()
        .tenant(Tenancy::make("teams").single_database().label("Team"))
        .dynamic_modules(true)
        .builder(true)
        .resource(ProjectResource)
        .resolve_roles(roles_for_viewer)
        .build();

    let multi_panel = Panel::make()
        .id("multi")
        .path("/multi")
        .brand_name("Multi-DB Workspace")
        .login::<User>()
        .tenant(
            Tenancy::make("tenant_dbs")
                .multi_database_url_column("database")
                .label("Workspace"),
        )
        .dynamic_modules(true)
        .builder(true)
        .resource(ProjectResource)
        .resolve_roles(roles_for_viewer)
        .build();

    app::testing::configure()
        .with_providers(|providers| {
            providers.add(
                PolyPanelServiceProvider::new(admin_panel)
                    .panel(single_panel)
                    .panel(multi_panel),
            );
        })
        .create()
}

fn payroll_schema(panel_id: &str) -> Value {
    json!({
        "panel": panel_id,
        "resource": {
            "slug": "payrolls",
            "label": "Payroll",
            "pluralLabel": "Payrolls",
            "recordTitleAttribute": "employee_name",
            "softDeletes": true
        },
        "form": {
            "columns": 2,
            "fields": [
                { "name": "employee_name", "kind": "text", "label": "Employee", "required": true, "indexed": true },
                { "name": "department", "kind": "text", "label": "Department", "required": true, "indexed": true },
                {
                    "name": "salary",
                    "kind": "number",
                    "label": "Salary",
                    "required": true,
                    "default": 5000,
                    "permissions": {
                        "view": ["admin", "hr"],
                        "edit": ["admin"]
                    }
                },
                {
                    "name": "secret_note",
                    "kind": "textarea",
                    "label": "Secret Note",
                    "permissions": {
                        "view": ["admin"],
                        "edit": ["admin"]
                    }
                }
            ]
        },
        "table": {
            "searchable": true,
            "columns": [
                { "name": "employee_name", "label": "Employee", "searchable": true, "sortable": true, "format": { "type": "text" } },
                { "name": "department", "label": "Department", "searchable": true, "sortable": true, "format": { "type": "text" } },
                { "name": "salary", "label": "Salary", "searchable": false, "sortable": true, "format": { "type": "number", "decimals": 0 } }
            ],
            "filters": []
        }
    })
}

async fn create_landlord_extra_tables() {
    let conn = laravel::db::default_connection().unwrap();
    conn.schema()
        .create("branch_projects", |table| {
            table.id();
            table.big_integer("team_id").nullable().index();
            table.string("title");
            table.timestamps();
        })
        .await
        .unwrap();

    conn.schema()
        .create("tenant_dbs", |table| {
            table.id();
            table.string("slug").unique();
            table.string("name");
            table.string("database");
        })
        .await
        .unwrap();

    conn.schema()
        .create("tenant_db_user", |table| {
            table.big_integer("tenant_db_id");
            table.big_integer("user_id");
        })
        .await
        .unwrap();
}

async fn provision_tenant_sqlite_schema(conn_name: &str, url: &str) {
    laravel::db::manager().add_connection(conn_name, ConnectionConfig::new(url));
    laravel::db::using_connection(conn_name, async {
        let conn = laravel::db::default_connection().unwrap();
        conn.schema()
            .create("branch_projects", |table| {
                table.id();
                // Notice: NO `team_id` / `tenant_id` column on traditional table in Multi-DB mode!
                table.string("title");
                table.timestamps();
            })
            .await
            .unwrap();

        conn.schema()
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
            })
            .await
            .unwrap();

        conn.schema()
            .create("dynamic_records", |table| {
                table.id();
                table.string("schema_key").index();
                table.integer("schema_version").default(1);
                table.string("tenant_id").nullable().index();
                table.string("context").nullable().index();
                table.text("payload");
                table.text("meta").nullable();
                table.timestamp("deleted_at").nullable();
                table.timestamps();
            })
            .await
            .unwrap();

        conn.schema()
            .create("dynamic_record_indexes", |table| {
                table.id();
                table.big_integer("record_id").index();
                table.string("schema_key").index();
                table.string("field_path").index();
                table.string("val_string").nullable().index();
                table.double("val_number").nullable().index();
                table.string("val_date").nullable().index();
            })
            .await
            .unwrap();

        conn.schema()
            .create("dynamic_record_revisions", |table| {
                table.id();
                table.big_integer("record_id").index();
                table.string("schema_key").index();
                table.integer("schema_version").default(1);
                table.string("tenant_id").nullable().index();
                table.string("action").index();
                table.string("actor_id").nullable().index();
                table.string("actor_name").nullable();
                table.text("before_payload").nullable();
                table.text("after_payload").nullable();
                table.text("changed_fields");
                table.timestamp("created_at").nullable();
            })
            .await
            .unwrap();
    })
    .await;
}

#[laravel::test(app = governance_app)]
async fn single_database_tenancy_isolates_resources_schemas_and_dynamic_records(app: Application) {
    create_landlord_extra_tables().await;

    let admin = create!(User::factory() { email: "admin.karim@example.com" })
        .await
        .unwrap();
    let dubai_only = create!(User::factory() { email: "admin.omar@example.com" })
        .await
        .unwrap();

    let cairo_id = laravel::db::table("teams")
        .filter(col("slug").eq("cairo"))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .as_i64()
        .unwrap();
    let dubai_id = laravel::db::table("teams")
        .filter(col("slug").eq("dubai"))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .as_i64()
        .unwrap();

    laravel::db::table("team_user")
        .insert(Values::new().set("team_id", cairo_id).set("user_id", admin.id))
        .await
        .unwrap();
    laravel::db::table("team_user")
        .insert(Values::new().set("team_id", dubai_id).set("user_id", admin.id))
        .await
        .unwrap();
    laravel::db::table("team_user")
        .insert(Values::new().set("team_id", dubai_id).set("user_id", dubai_only.id))
        .await
        .unwrap();

    // Non-member cannot access Cairo.
    app.get("/single/cairo/projects")
        .acting_as(&dubai_only)
        .await
        .assert_not_found();

    // Traditional table rows are isolated by `team_id` in the shared database.
    app.post("/single/cairo/projects")
        .acting_as(&admin)
        .json(json!({ "title": "Cairo Shared-DB Project" }))
        .await
        .assert_redirect_to("/single/cairo/projects");

    app.post("/single/dubai/projects")
        .acting_as(&admin)
        .json(json!({ "title": "Dubai Shared-DB Project" }))
        .await
        .assert_redirect_to("/single/dubai/projects");

    app.get("/single/cairo/projects")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("panel.tenant.mode", "single_database")
        .equals("records.total", 1)
        .equals("records.data.0.title", "Cairo Shared-DB Project");

    // Publish dynamic module `single.payrolls` in Cairo ONLY -> Dubai gets 404 until Dubai publishes its own!
    app.post("/single/cairo/builder/modules")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({
            "schema_key": "single.payrolls",
            "status": "published",
            "schema": payroll_schema("single")
        }))
        .await
        .assert_status(201);

    app.post("/single/cairo/payrolls")
        .acting_as(&admin)
        .json(json!({
            "employee_name": "Salma Cairo",
            "department": "Finance",
            "salary": 9500
        }))
        .await
        .assert_redirect_to("/single/cairo/payrolls");

    app.get("/single/dubai/payrolls")
        .acting_as(&admin)
        .await
        .assert_not_found();

    // Publish `single.payrolls` in Dubai too -> Dubai sees 0 records while Cairo sees its 1 record!
    app.post("/single/dubai/builder/modules")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({
            "schema_key": "single.payrolls",
            "status": "published",
            "schema": payroll_schema("single")
        }))
        .await
        .assert_status(201);

    app.get("/single/dubai/payrolls")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("records.total", 0);

    app.get("/single/cairo/payrolls")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("records.total", 1)
        .equals("records.data.0.employee_name", "Salma Cairo");
}

#[laravel::test(app = governance_app)]
async fn multi_database_tenancy_switches_dedicated_sqlite_per_tenant_and_restores_landlord(app: Application) {
    create_landlord_extra_tables().await;

    let landlord_conn_before = laravel::db::manager().default_connection_name();

    let temp_dir = std::env::temp_dir().join(format!(
        "polypanel_rust_multidb_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&temp_dir).unwrap();

    let alpha_file = temp_dir.join("alpha.sqlite");
    let beta_file = temp_dir.join("beta.sqlite");
    let alpha_url = format!("sqlite://{}?mode=rwc", alpha_file.display());
    let beta_url = format!("sqlite://{}?mode=rwc", beta_file.display());

    provision_tenant_sqlite_schema("polypanel_tenant_alpha", &alpha_url).await;
    provision_tenant_sqlite_schema("polypanel_tenant_beta", &beta_url).await;

    let admin = create!(User::factory() { email: "admin.multi@example.com" })
        .await
        .unwrap();

    let alpha_id = laravel::db::table("tenant_dbs")
        .insert_get_id(
            Values::new()
                .set("slug", "alpha")
                .set("name", "Alpha Corp")
                .set("database", alpha_url.as_str()),
            "id",
        )
        .await
        .unwrap();
    let beta_id = laravel::db::table("tenant_dbs")
        .insert_get_id(
            Values::new()
                .set("slug", "beta")
                .set("name", "Beta Holdings")
                .set("database", beta_url.as_str()),
            "id",
        )
        .await
        .unwrap();

    laravel::db::table("tenant_db_user")
        .insert(Values::new().set("tenant_db_id", alpha_id).set("user_id", admin.id))
        .await
        .unwrap();
    laravel::db::table("tenant_db_user")
        .insert(Values::new().set("tenant_db_id", beta_id).set("user_id", admin.id))
        .await
        .unwrap();

    // Create traditional records in Alpha's dedicated SQLite file and Beta's dedicated SQLite file!
    app.post("/multi/alpha/projects")
        .acting_as(&admin)
        .json(json!({ "title": "Alpha Dedicated SQLite Project" }))
        .await
        .assert_redirect_to("/multi/alpha/projects");

    app.post("/multi/beta/projects")
        .acting_as(&admin)
        .json(json!({ "title": "Beta Dedicated SQLite Project" }))
        .await
        .assert_redirect_to("/multi/beta/projects");

    // Landlord DB `branch_projects` has 0 rows, and default connection is cleanly restored!
    assert_eq!(laravel::db::manager().default_connection_name(), landlord_conn_before);
    assert_eq!(laravel::db::table("branch_projects").count().await.unwrap(), 0);

    // Alpha has id=1 in alpha.sqlite; Beta ALSO has id=1 in beta.sqlite!
    app.get("/multi/alpha/projects")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("panel.tenant.mode", "multi_database")
        .equals("panel.tenant.name", "Alpha Corp")
        .equals("records.total", 1)
        .equals("records.data.0.id", 1)
        .equals("records.data.0.title", "Alpha Dedicated SQLite Project");

    app.get("/multi/beta/projects")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("panel.tenant.mode", "multi_database")
        .equals("panel.tenant.name", "Beta Holdings")
        .equals("records.total", 1)
        .equals("records.data.0.id", 1)
        .equals("records.data.0.title", "Beta Dedicated SQLite Project");

    // Dynamic schemas & records in Multi-DB mode also live inside each tenant's own SQLite database!
    app.post("/multi/alpha/builder/modules")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({
            "schema_key": "multi.payrolls",
            "status": "published",
            "schema": payroll_schema("multi")
        }))
        .await
        .assert_status(201);

    app.post("/multi/alpha/payrolls")
        .acting_as(&admin)
        .json(json!({
            "employee_name": "Alpha Lead",
            "department": "Core",
            "salary": 15000
        }))
        .await
        .assert_redirect_to("/multi/alpha/payrolls");

    // Beta DB does NOT have `multi.payrolls`; Landlord DB has 0 dynamic records.
    app.get("/multi/beta/payrolls")
        .acting_as(&admin)
        .await
        .assert_not_found();
    assert_eq!(laravel::db::table("dynamic_records").count().await.unwrap(), 0);

    let alpha_dyn_count = laravel::db::using_connection("polypanel_tenant_alpha", async {
        laravel::db::table("dynamic_records").count().await.unwrap()
    })
    .await;
    assert_eq!(alpha_dyn_count, 1);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[laravel::test(app = governance_app)]
async fn field_level_rbac_and_immutable_revisions_with_rbac_safe_restore(app: Application) {
    let admin = create!(User::factory() { name: "Admin Sara".to_owned(), email: "admin.sara@example.com" })
        .await
        .unwrap();
    let hr = create!(User::factory() { name: "HR Mona".to_owned(), email: "hr.mona@example.com" })
        .await
        .unwrap();
    let staff = create!(User::factory() { name: "Staff Ali".to_owned(), email: "staff.ali@example.com" })
        .await
        .unwrap();

    // Publish payroll module on `/gov` panel.
    app.post("/gov/builder/modules")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({
            "schema_key": "gov.payrolls",
            "status": "published",
            "schema": payroll_schema("gov")
        }))
        .await
        .assert_status(201);

    // 1. Admin creates payroll record -> Revision #1 (`created`).
    app.post("/gov/payrolls")
        .acting_as(&admin)
        .json(json!({
            "employee_name": "Hossam",
            "department": "Engineering",
            "salary": 10000,
            "secret_note": "Top performer"
        }))
        .await
        .assert_redirect_to("/gov/payrolls");

    // 2. Staff cannot view `salary` or `secret_note` in table columns or record payload.
    let staff_list = app.get("/gov/payrolls").acting_as(&staff).await;
    let staff_inertia = staff_list.assert_ok().assert_inertia();
    assert_eq!(
        staff_inertia.prop("table.columns").unwrap().as_array().unwrap().len(),
        2
    );
    let staff_row = &staff_inertia.prop("records.data").unwrap().as_array().unwrap()[0];
    assert_eq!(staff_row["employee_name"], json!("Hossam"));
    assert!(staff_row.get("salary").is_none());
    assert!(staff_row.get("secret_note").is_none());

    // 3. HR sees `salary` marked `readOnly: true`, does NOT see `secret_note`,
    //    and a crafted PUT attempting to tamper `salary` to 999999 is blocked on server!
    let hr_edit = app.get("/gov/payrolls/1/edit").acting_as(&hr).await;
    let hr_inertia = hr_edit.assert_ok().assert_inertia();
    let hr_fields = hr_inertia.prop("form.fields").unwrap().as_array().unwrap().clone();
    assert_eq!(hr_fields.len(), 3);
    assert_eq!(hr_fields[2]["name"], json!("salary"));
    assert_eq!(hr_fields[2]["readOnly"], json!(true));
    assert!(hr_inertia.prop("record").unwrap().get("secret_note").is_none());

    app.put("/gov/payrolls/1")
        .acting_as(&hr)
        .json(json!({
            "employee_name": "Hossam",
            "department": "Platform Engineering",
            "salary": 999999,
            "secret_note": "Tampered"
        }))
        .await
        .assert_redirect_to("/gov/payrolls");

    app.get("/gov/payrolls/1")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("record.department", "Platform Engineering")
        .equals("record.salary", 10000)
        .equals("record.secret_note", "Top performer");

    // 4. Admin updates salary to 12500 -> Revision #3 (`updated`).
    app.put("/gov/payrolls/1")
        .acting_as(&admin)
        .json(json!({
            "employee_name": "Hossam",
            "department": "Platform Engineering",
            "salary": 12500,
            "secret_note": "Promoted"
        }))
        .await
        .assert_redirect_to("/gov/payrolls");

    // 5. Inspect revisions: Admin sees full history; Staff sees redacted revisions!
    let admin_revs_resp: Value = app
        .get("/gov/payrolls/1/revisions")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .json();
    let revs = admin_revs_resp["revisions"].as_array().unwrap();
    assert_eq!(revs.len(), 3);
    assert_eq!(revs[0]["action"], json!("updated"));
    assert_eq!(revs[0]["after_payload"]["salary"], json!(12500));
    let first_rev_id = revs[2]["id"].as_i64().unwrap();
    assert_eq!(revs[2]["action"], json!("created"));

    let staff_revs_resp: Value = app
        .get("/gov/payrolls/1/revisions")
        .acting_as(&staff)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .json();
    let staff_rev0 = &staff_revs_resp["revisions"].as_array().unwrap()[0];
    assert!(staff_rev0["after_payload"].get("salary").is_none());
    assert!(staff_rev0["after_payload"].get("secret_note").is_none());

    // 6. HR restores Revision #1 -> `department` reverts to 'Engineering' while `salary` stays 12500!
    let hr_restored: Value = app
        .post(format!("/gov/payrolls/1/revisions/{first_rev_id}/restore"))
        .acting_as(&hr)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .json();
    assert_eq!(hr_restored["ok"], json!(true));
    assert_eq!(hr_restored["record"]["department"], json!("Engineering"));
    assert_eq!(hr_restored["record"]["salary"], json!(12500));

    // 7. Admin restores Revision #1 -> `salary` also reverts to 10000 and logs `reverted` revision!
    let admin_restored: Value = app
        .post(format!("/gov/payrolls/1/revisions/{first_rev_id}/restore"))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .json();
    assert_eq!(admin_restored["record"]["salary"], json!(10000));
    assert_eq!(admin_restored["record"]["secret_note"], json!("Top performer"));

    let final_revs: Value = app
        .get("/gov/payrolls/1/revisions")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .json();
    let final_list = final_revs["revisions"].as_array().unwrap();
    assert_eq!(final_list.len(), 5);
    assert_eq!(final_list[0]["action"], json!("reverted"));
}
