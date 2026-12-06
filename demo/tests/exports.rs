use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::record::Record;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

async fn exports() -> Vec<serde_json::Map<String, serde_json::Value>> {
    laravel::db::table("exports")
        .get::<Record>()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.0)
        .collect()
}

#[laravel::test]
async fn large_exports_are_queued_and_downloaded_from_the_notification(app: Application) {
    let disk = laravel::storage::fake("local").unwrap();
    let admin = admin().await;

    app.get("/admin/customers")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("table.exportable", true)
        .equals("table.queueExportsOver", 5);
    app.get("/admin/products")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("table.queueExportsOver", serde_json::Value::Null);

    // Seven customers are more than the table exports at once.
    let response = app
        .get("/admin/customers/export?sort=name")
        .acting_as(&admin)
        .header("Referer", "/admin/customers?sort=name")
        .await;
    response.assert_redirect_to("/admin/customers?sort=name");
    app.get("/admin/customers")
        .acting_as(&admin)
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .flash(
            "polypanel.message",
            "Your export has started. You'll get a notification when it's ready to download.",
        );

    // The job wrote the file, in the list's order.
    let export = &exports().await[0];
    assert_eq!(export["resource"], "customers");
    assert_eq!(export["user_id"], admin.id);
    assert_eq!(export["total_rows"], 7);
    assert_eq!(export["processed_rows"], 7);
    assert!(!export["completed_at"].is_null());
    let path = export["file_path"].as_str().unwrap();
    assert!(path.starts_with("polypanel-exports/"), "{path}");
    let file = String::from_utf8(laravel::storage::get(path).await.unwrap().to_vec()).unwrap();
    let lines: Vec<&str> = file.split("\r\n").filter(|line| !line.is_empty()).collect();
    assert_eq!(lines.len(), 8);
    assert!(lines[0].starts_with("Name,Phone,Country,Active,Joined"), "{}", lines[0]);
    let mut names: Vec<&str> = lines[1..].iter().map(|line| line.split(',').next().unwrap()).collect();
    let sorted = {
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted
    };
    assert_eq!(names, sorted);
    names.dedup();
    assert_eq!(names.len(), 7);
    disk.assert_exists(path).await;

    // The notification links to the download.
    let list = app.get("/admin/notifications").acting_as(&admin).await.json();
    let item = &list["notifications"][0];
    assert_eq!(item["title"], "Export completed");
    assert_eq!(item["body"], "Your export of :count rows is ready.");
    assert_eq!(item["params"]["count"], 7);
    assert_eq!(item["color"], "success");
    let id = export["id"].as_i64().unwrap();
    let url = format!("/admin/exports/{id}/download");
    assert_eq!(item["actions"][0]["url"], url);
    assert_eq!(item["actions"][0]["newTab"], true);

    let download = app.get(&url).acting_as(&admin).await;
    download.assert_ok();
    assert_eq!(download.text(), file);
    let today = laravel::now().strftime("%Y-%m-%d").to_string();
    download.assert_header(
        "content-disposition",
        &format!("attachment; filename=\"customers-{today}.csv\""),
    );
    // Only for the user who asked for it.
    let other = create!(User::factory() { email: "other@example.com" }).await.unwrap();
    app.get(&url).acting_as(&other).await.assert_not_found();
    app.get(&url).await.assert_redirect_to("/admin/login");
    app.get("/admin/exports/99/download")
        .acting_as(&admin)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn small_exports_still_download_right_away(app: Application) {
    laravel::storage::fake("local").unwrap();
    let admin = admin().await;
    let ids: Vec<String> = laravel::db::table("customers")
        .limit(2)
        .get::<Record>()
        .await
        .unwrap()
        .iter()
        .map(|row| row.0["id"].to_string())
        .collect();

    let selected = app
        .get(format!("/admin/customers/export?ids={}", ids.join(",")))
        .acting_as(&admin)
        .await;
    selected.assert_ok();
    assert_eq!(selected.text().matches("\r\n").count(), 3);
    // A search that leaves few rows too.
    let searched = app.get("/admin/customers/export?search=Sara").acting_as(&admin).await;
    searched.assert_ok();
    assert!(searched.text().contains("Sara Ali"));
    assert!(exports().await.is_empty());
}

#[laravel::test]
async fn the_queue_endpoint_queues_any_export_of_a_table_that_queues_them(app: Application) {
    laravel::storage::fake("local").unwrap();
    let admin = admin().await;
    let first = laravel::db::table("customers")
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .clone();

    app.post(format!("/admin/customers/export?ids={first}"))
        .acting_as(&admin)
        .header("Referer", "/admin/customers")
        .await
        .assert_redirect_to("/admin/customers");
    let export = &exports().await[0];
    assert_eq!(export["total_rows"], 1);
    let file = String::from_utf8(
        laravel::storage::get(export["file_path"].as_str().unwrap())
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert_eq!(file.matches("\r\n").count(), 2);

    // Tables that don't queue exports refuse it.
    app.post("/admin/products/export")
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.post("/admin/catalog/categories/export")
        .acting_as(&admin)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn queued_exports_read_large_tables_a_chunk_at_a_time(app: Application) {
    laravel::storage::fake("local").unwrap();
    let admin = admin().await;
    let now = laravel::now();
    for number in 0..1200 {
        laravel::db::table("customers")
            .insert(laravel::db::values! {
                name: format!("Customer {number:04}"),
                email: format!("customer{number}@example.com"),
                is_active: true,
                created_at: &now,
                updated_at: &now,
            })
            .await
            .unwrap();
    }

    app.get("/admin/customers/export?search=Customer&sort=name")
        .acting_as(&admin)
        .header("Referer", "/admin/customers")
        .await
        .assert_redirect();
    let export = &exports().await[0];
    assert_eq!(export["total_rows"], 1200);
    assert_eq!(export["processed_rows"], 1200);
    let file = String::from_utf8(
        laravel::storage::get(export["file_path"].as_str().unwrap())
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    let lines: Vec<&str> = file.split("\r\n").filter(|line| !line.is_empty()).collect();
    assert_eq!(lines.len(), 1201);
    assert!(lines[1].starts_with("Customer 0000,"));
    assert!(lines[1200].starts_with("Customer 1199,"));
    // Every customer once.
    let mut names: Vec<&str> = lines[1..].iter().map(|line| line.split(',').next().unwrap()).collect();
    names.dedup();
    assert_eq!(names.len(), 1200);
}
