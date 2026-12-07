use app::models::User;
use laravel::db::col;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::record::Record;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

/// What Inertia's client sends with each visit, so validation errors redirect back.
const INERTIA_ACCEPT: &str = "text/html, application/xhtml+xml";

/// A one-pixel PNG.
const PNG: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0xd, 0xa, 0x1a, 0xa, 0x0, 0x0, 0x0, 0xd, 0x49, 0x48, 0x44, 0x52, 0x0, 0x0, 0x0, 0x1, 0x0,
    0x0, 0x0, 0x1, 0x8, 0x2, 0x0, 0x0, 0x0, 0x90, 0x77, 0x53, 0xde, 0x0, 0x0, 0x0, 0xc, 0x49, 0x44, 0x41, 0x54, 0x78,
    0x9c, 0x63, 0x50, 0x4d, 0x7e, 0xd, 0x0, 0x2, 0x24, 0x1, 0x74, 0x9a, 0x1a, 0x41, 0xd4, 0x0, 0x0, 0x0, 0x0, 0x49,
    0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

const PDF: &[u8] = b"%PDF-1.4\n1 0 obj << >> endobj\ntrailer << >>\n%%EOF\n";

async fn row(table: &str, column: &str, value: &str) -> serde_json::Map<String, serde_json::Value> {
    laravel::db::table(table.to_owned())
        .filter(col(column).eq(value.to_owned()))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("no {table} row with {column} {value}"))
        .0
}

#[laravel::test]
async fn uploads_work_inside_repeater_items_and_builder_blocks(app: Application) {
    let disk = laravel::storage::fake("public").unwrap();
    let admin = admin().await;
    let upload = |url: &'static str, field: &'static str| {
        app.post(url)
            .acting_as(&admin)
            .header("Accept", "application/json")
            .attach("file", Attachment::from_data(PNG.to_vec(), "red.png"))
            .form([("field", field), ("record", "1")])
    };

    // A field inside a repeater is named by its place in the schema.
    let first = upload("/admin/products/upload", "variants.photo").await;
    first.assert_ok();
    let photo = first.json()["path"].as_str().unwrap().to_owned();
    assert!(photo.starts_with("variants/"), "{photo}");
    disk.assert_exists(&photo).await;
    // Only upload fields take files.
    upload("/admin/products/upload", "variants.sku")
        .await
        .assert_not_found();
    upload("/admin/products/upload", "variants.nothing")
        .await
        .assert_not_found();

    let mut record = app
        .get("/admin/products/1/edit")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .prop("record")
        .cloned()
        .unwrap();
    record["channels"] = json!(["web"]);

    // A path in an item that this session didn't upload is refused, under the item's key.
    record["variants"] = json!([
        { "name": "Red", "sku": "KB-001-RED", "price": 99, "on_sale": false, "photo": "variants/someone-else.png" },
    ]);
    app.put("/admin/products/1")
        .acting_as(&admin)
        .from("/admin/products/1/edit")
        .json(&record)
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["variants.0.photo"]);

    record["variants"][0]["photo"] = json!(photo);
    app.put("/admin/products/1")
        .acting_as(&admin)
        .with_cookies_from(&first)
        .json(&record)
        .await
        .assert_redirect_to("/admin/products");
    let saved = row("products", "id", "1").await;
    assert!(saved["variants"].as_str().unwrap().contains(&photo));

    // The edit page carries the nested file's URL.
    let edit = app.get("/admin/products/1/edit").acting_as(&admin).await;
    let files = edit.assert_inertia().prop("record._files").cloned().unwrap();
    assert!(files[&photo].as_str().unwrap().ends_with(&photo));

    // Removing the item deletes its file.
    let mut record = edit.assert_inertia().prop("record").cloned().unwrap();
    record.as_object_mut().unwrap().remove("_files");
    record["channels"] = json!(["web"]);
    record["variants"] = json!([]);
    app.put("/admin/products/1")
        .acting_as(&admin)
        .json(&record)
        .await
        .assert_redirect_to("/admin/products");
    disk.assert_missing(&photo).await;

    // A builder block's field: the builder, the block, then the field.
    let block = upload("/admin/catalog/collections/upload", "content.image.image").await;
    block.assert_ok();
    let image = block.json()["path"].as_str().unwrap().to_owned();
    assert!(image.starts_with("collections/"), "{image}");
    app.post("/admin/catalog/collections")
        .acting_as(&admin)
        .with_cookies_from(&block)
        .json(json!({
            "name": "Lookbook",
            "slug": "lookbook",
            "content": [{ "type": "image", "data": { "image": image, "caption": "Desk setup" } }],
        }))
        .await
        .assert_redirect();
    let saved = row("collections", "slug", "lookbook").await;
    assert!(saved["content"].as_str().unwrap().contains(&image));
}

#[laravel::test]
async fn live_fields_run_inside_repeaters_relation_managers_and_action_modals(app: Application) {
    let admin = admin().await;

    // In a repeater item, with `../` reaching the product's own SKU.
    let response = app
        .post("/admin/products/form-state")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({
            "field": "variants.1.name",
            "data": {
                "sku": "KB-001",
                "variants": [
                    { "name": "Blue", "sku": "B" },
                    { "name": "Red velvet", "sku": "" },
                ],
            },
        }))
        .await;
    response.assert_ok();
    assert_eq!(
        response.json()["changes"],
        json!({ "variants": [
            { "name": "Blue", "sku": "B" },
            { "name": "Red velvet", "sku": "KB-001-RED-VELVET" },
        ] })
    );

    // A relation manager's form.
    let category = row("categories", "slug", "keyboards").await["id"].clone();
    let state = |body: serde_json::Value| {
        app.post(format!(
            "/admin/catalog/categories/{category}/relations/products/form-state"
        ))
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(body)
    };
    let response = state(json!({ "field": "name", "data": { "name": "Split keyboard", "sku": "" } })).await;
    response.assert_ok();
    assert_eq!(response.json()["changes"], json!({ "sku": "SPLIT-KEYBOARD" }));
    let response = state(json!({ "field": "name", "data": { "name": "Split keyboard", "sku": "SK-1" } })).await;
    assert_eq!(response.json()["changes"], json!({}));

    // An action's form, for the record it runs on.
    let product = row("products", "sku", "KB-001").await["id"].clone();
    let action = |body: serde_json::Value| {
        app.post("/admin/products/actions/record/restock/form-state")
            .acting_as(&admin)
            .header("Accept", "application/json")
            .json(body)
    };
    let response =
        action(json!({ "_record": product, "field": "box", "data": { "box": "24", "quantity": null } })).await;
    response.assert_ok();
    assert_eq!(response.json()["changes"], json!({ "quantity": 24 }));
    action(json!({ "_record": 999, "field": "box", "data": { "box": "24" } }))
        .await
        .assert_not_found();
    app.post("/admin/products/actions/record/nothing/form-state")
        .acting_as(&admin)
        .json(json!({ "_record": product, "field": "box", "data": {} }))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn action_modals_upload_files(app: Application) {
    let disk = laravel::storage::fake("public").unwrap();
    let admin = admin().await;
    let product = row("products", "sku", "KB-001").await["id"].clone();
    let record = product.to_string();
    let upload = |name: &'static str, bytes: Vec<u8>| {
        app.post("/admin/products/actions/record/attach_file/upload")
            .acting_as(&admin)
            .header("Accept", "application/json")
            .attach("file", Attachment::from_data(bytes, name))
            .form([("field", "file"), ("record", record.as_str())])
    };

    // The field's rules apply.
    upload("notes.txt", b"hello".to_vec()).await.assert_status(422);

    let uploaded = upload("manual.pdf", PDF.to_vec()).await;
    uploaded.assert_ok();
    let path = uploaded.json()["path"].as_str().unwrap().to_owned();
    assert!(path.starts_with("product-files/"), "{path}");
    disk.assert_exists(&path).await;

    // A path this session didn't upload is refused.
    app.post("/admin/products/actions/record/attach_file")
        .acting_as(&admin)
        .from("/admin/products")
        .json(json!({ "_record": product, "file": "product-files/someone-else.pdf" }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["file"]);

    app.post("/admin/products/actions/record/attach_file")
        .acting_as(&admin)
        .from("/admin/products")
        .with_cookies_from(&uploaded)
        .json(json!({ "_record": product, "file": path }))
        .await
        .assert_redirect_to("/admin/products");
    let saved = row("products", "sku", "KB-001").await;
    let attachments: Vec<String> = serde_json::from_str(saved["attachments"].as_str().unwrap()).unwrap();
    assert_eq!(attachments, vec![path]);

    // Only for a record the viewer can see the action on.
    upload("manual.pdf", PDF.to_vec()).await.assert_ok();
    app.post("/admin/products/actions/record/attach_file/upload")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .attach("file", Attachment::from_data(PDF.to_vec(), "manual.pdf"))
        .form([("field", "file"), ("record", "999")])
        .await
        .assert_not_found();
}
