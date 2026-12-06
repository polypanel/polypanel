use app::models::User;
use laravel::db::col;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::record::Record;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

async fn product(sku: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    laravel::db::table("products")
        .filter(col("sku").eq(sku))
        .first::<Record>()
        .await
        .unwrap()
        .map(|row| row.0)
}

async fn imports() -> Vec<serde_json::Map<String, serde_json::Value>> {
    laravel::db::table("imports")
        .get::<Record>()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.0)
        .collect()
}

const CSV: &str = "Product,Code,Category,Price,Qty,Status,Featured,Notes\r\n\
Desk Lamp,DL-010,Mice,\"1,250.50\",25,published,yes,ignored\r\n\
\"Monitor Arm, steel\",MA-011,,79,,,no,\r\n\
Broken Price,BP-012,Mice,cheap,3,draft,no,\r\n\
Unknown Category,UC-013,Garden,10,1,draft,no,\r\n\
Wrong Status,WS-014,,10,1,sold,no,\r\n\
4K Monitor (restocked),MN-003,Monitors,379,30,published,yes,\r\n";

fn columns() -> String {
    json!({
        "name": "Product",
        "sku": "Code",
        "category_id": "Category",
        "price": "Price",
        "stock": "Qty",
        "status": "Status",
        "is_featured": "Featured",
    })
    .to_string()
}

#[laravel::test]
async fn the_list_page_offers_an_import_with_its_columns_and_an_example(app: Application) {
    let admin = admin().await;

    let page = app.get("/admin/products").acting_as(&admin).await;
    page.assert_inertia()
        .equals("table.importer.maxRows", 5000)
        .equals("table.importer.columns.0.name", "name")
        .equals("table.importer.columns.0.label", "Name")
        .equals("table.importer.columns.0.required", true)
        .equals("table.importer.columns.0.guesses", json!(["product", "title"]))
        .equals("table.importer.columns.1.label", "SKU")
        .equals("table.importer.columns.2.required", false);
    // Tables without one have none.
    app.get("/admin/customers")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("table.importer", serde_json::Value::Null);

    let example = app.get("/admin/products/import/example").acting_as(&admin).await;
    example.assert_ok();
    assert_eq!(
        example.text(),
        "Name,SKU,Category,Price,Stock,Status,Featured\r\nDesk Lamp,DL-010,Accessories,39.90,25,draft,no\r\n"
    );
    app.get("/admin/customers/import/example")
        .acting_as(&admin)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn an_import_creates_and_updates_records_and_reports_the_rows_that_failed(app: Application) {
    laravel::storage::fake("local").unwrap();
    let admin = admin().await;

    let response = app
        .post("/admin/products/import")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(CSV.as_bytes().to_vec(), "products.csv"))
        .form([("columns", columns())])
        .await;
    response.assert_redirect_to("/admin/products");
    app.get("/admin/products")
        .acting_as(&admin)
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .flash(
            "polypanel.message",
            "Your import has started. You'll get a notification when it's done.",
        );

    // New products, cast and with their category's key.
    let lamp = product("DL-010").await.unwrap();
    assert_eq!(lamp["name"], "Desk Lamp");
    assert_eq!(lamp["price"], 1250.5);
    assert_eq!(lamp["stock"], 25);
    assert_eq!(lamp["status"], "published");
    assert_eq!(lamp["is_featured"], 1);
    let mice = laravel::db::table("categories")
        .filter(col("name").eq("Mice"))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0["id"]
        .clone();
    assert_eq!(lamp["category_id"], mice);
    assert!(!lamp["created_at"].is_null());
    // Empty cells: no category, and the `before_save` hook's draft and zero stock.
    let arm = product("MA-011").await.unwrap();
    assert_eq!(arm["name"], "Monitor Arm, steel");
    assert!(arm["category_id"].is_null());
    assert_eq!(arm["status"], "draft");
    assert_eq!(arm["stock"], 0);
    // A known SKU updates that product.
    let monitor = product("MN-003").await.unwrap();
    assert_eq!(monitor["name"], "4K Monitor (restocked)");
    assert_eq!(monitor["stock"], 30);
    assert_eq!(monitor["price"], 379.0);
    // Rows that fail aren't saved.
    for sku in ["BP-012", "UC-013", "WS-014"] {
        assert!(product(sku).await.is_none(), "{sku}");
    }

    // The import's counts, and the reasons for each failed row.
    let import = &imports().await[0];
    assert_eq!(import["resource"], "products");
    assert_eq!(import["file_name"], "products.csv");
    assert_eq!(import["total_rows"], 6);
    assert_eq!(import["processed_rows"], 6);
    assert_eq!(import["successful_rows"], 3);
    assert!(!import["completed_at"].is_null());
    assert_eq!(import["user_id"], admin.id);
    let id = import["id"].as_i64().unwrap();
    let failed: Vec<String> = laravel::db::table("failed_import_rows")
        .filter(col("import_id").eq(id))
        .get::<Record>()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.0["validation_error"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        failed,
        [
            "The Price must be a number.",
            "The selected Category is invalid.",
            "The selected Status is invalid.",
        ]
    );
    // The uploaded file is gone once the import has run.
    let path = import["file_path"].as_str().unwrap();
    assert!(!laravel::storage::exists(path).await.unwrap());

    // The report reaches the bell.
    let list = app.get("/admin/notifications").acting_as(&admin).await.json();
    let item = &list["notifications"][0];
    assert_eq!(item["title"], "Import completed");
    assert_eq!(
        item["body"],
        ":successful of :total rows were imported; :failed failed."
    );
    assert_eq!(
        item["params"],
        json!({ "count": 6, "total": 6, "successful": 3, "failed": 3 })
    );
    assert_eq!(item["color"], "warning");
    assert_eq!(item["actions"][0]["url"], "/admin/products");
    let download = item["actions"][1]["url"].as_str().unwrap().to_owned();
    assert_eq!(download, format!("/admin/imports/{id}/failed-rows"));
    assert_eq!(item["actions"][1]["newTab"], true);

    // The failed rows, as the file had them, with why each failed.
    let csv = app.get(&download).acting_as(&admin).await;
    csv.assert_ok();
    assert_eq!(
        csv.text(),
        "Product,Code,Category,Price,Qty,Status,Featured,Error\r\n\
Broken Price,BP-012,Mice,cheap,3,draft,no,The Price must be a number.\r\n\
Unknown Category,UC-013,Garden,10,1,draft,no,The selected Category is invalid.\r\n\
Wrong Status,WS-014,,10,1,sold,no,The selected Status is invalid.\r\n"
    );
    // Only for the user who ran it.
    let other = create!(User::factory() { email: "other@example.com" }).await.unwrap();
    app.get(&download).acting_as(&other).await.assert_not_found();
    app.get(&download).await.assert_redirect_to("/admin/login");
}

#[laravel::test]
async fn a_clean_import_says_every_row_was_imported(app: Application) {
    laravel::storage::fake("local").unwrap();
    let admin = admin().await;
    let csv = "name,sku,price\nPen,PN-1,2\nPad,PD-2,4\n";
    app.post("/admin/products/import")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(csv.as_bytes().to_vec(), "stationery.csv"))
        .form([(
            "columns",
            json!({ "name": "name", "sku": "sku", "price": "price" }).to_string(),
        )])
        .await
        .assert_redirect_to("/admin/products");
    assert_eq!(product("PD-2").await.unwrap()["price"], 4.0);
    let list = app.get("/admin/notifications").acting_as(&admin).await.json();
    let item = &list["notifications"][0];
    assert_eq!(item["body"], "All :count rows were imported.");
    assert_eq!(item["params"]["count"], 2);
    assert_eq!(item["color"], "success");
    assert_eq!(item["actions"].as_array().unwrap().len(), 1);
}

#[laravel::test]
async fn an_import_checks_the_file_and_its_columns_before_it_queues(app: Application) {
    laravel::storage::fake("local").unwrap();
    let admin = admin().await;
    let send = |name: &'static str, body: &str, columns: serde_json::Value| {
        app.post("/admin/products/import")
            .acting_as(&admin)
            .header("Accept", "application/json")
            .attach("file", Attachment::from_data(body.as_bytes().to_vec(), name))
            .form([("columns", columns.to_string())])
    };
    let all = json!({ "name": "name", "sku": "sku", "price": "price" });

    let wrong = send("products.xlsx", "name,sku,price\nPen,PN-1,2\n", all.clone()).await;
    wrong.assert_status(422);
    assert_eq!(wrong.json()["errors"]["file"][0], "The file must be a CSV file.");

    let empty = send("products.csv", "name,sku,price\n\n", all.clone()).await;
    assert_eq!(empty.json()["errors"]["file"][0], "The file has no rows.");

    // Required columns must be matched to a header the file has.
    let unmatched = send("products.csv", "name,code,price\nPen,PN-1,2\n", all.clone()).await;
    unmatched.assert_status(422);
    assert_eq!(
        unmatched.json()["errors"]["columns.sku"][0],
        "Choose the column for SKU."
    );
    let missing = send(
        "products.csv",
        "name,sku,price\nPen,PN-1,2\n",
        json!({ "name": "name" }),
    )
    .await;
    let errors = missing.json()["errors"].clone();
    assert_eq!(errors["columns.sku"][0], "Choose the column for SKU.");
    assert_eq!(errors["columns.price"][0], "Choose the column for Price.");

    // Too many rows.
    let mut big = String::from("name,sku,price\n");
    for row in 0..5001 {
        big.push_str(&format!("Item {row},IT-{row},1\n"));
    }
    let large = send("products.csv", &big, all.clone()).await;
    assert_eq!(large.json()["errors"]["file"][0], "The file has more than 5000 rows.");

    assert!(imports().await.is_empty());

    // Guests, and resources without an importer.
    app.post("/admin/products/import")
        .attach("file", Attachment::from_data(b"name\nPen\n".to_vec(), "a.csv"))
        .await
        .assert_redirect_to("/admin/login");
    app.post("/admin/customers/import")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(b"name\nPen\n".to_vec(), "a.csv"))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn the_import_messages_are_in_the_viewers_language(app: Application) {
    laravel::storage::fake("local").unwrap();
    let admin = admin().await;
    let arabic = app
        .post("/admin/locale")
        .acting_as(&admin)
        .json(json!({ "locale": "ar" }))
        .await;
    let refused = app
        .post("/admin/products/import")
        .acting_as(&admin)
        .with_cookies_from(&arabic)
        .header("Accept", "application/json")
        .attach(
            "file",
            Attachment::from_data(b"name,sku,price\nPen,PN-1,2\n".to_vec(), "a.csv"),
        )
        .form([("columns", json!({ "name": "name", "price": "price" }).to_string())])
        .await;
    assert_eq!(refused.json()["errors"]["columns.sku"][0], "اختر عمود رمز المنتج.");
}
