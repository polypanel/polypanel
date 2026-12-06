use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

const INERTIA_ACCEPT: &str = "text/html, application/xhtml+xml";

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

async fn collection(slug: &str) -> i64 {
    laravel::db::table("collections")
        .filter(laravel::db::col("slug").eq(slug))
        .value("id")
        .await
        .unwrap()
        .unwrap()
}

/// The stored `content` of a collection, parsed.
async fn content(slug: &str) -> serde_json::Value {
    let text: Option<String> = laravel::db::table("collections")
        .filter(laravel::db::col("slug").eq(slug))
        .value("content")
        .await
        .unwrap();
    serde_json::from_str(&text.unwrap()).unwrap()
}

#[laravel::test]
async fn the_form_describes_the_editor_and_the_blocks(app: Application) {
    let admin = admin().await;
    let page = app.get("/admin/catalog/collections/create").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    let fields = inertia.prop("form.fields").unwrap().as_array().unwrap().clone();
    let field = |name: &str| fields.iter().find(|field| field["name"] == name).unwrap().clone();

    assert_eq!(field("body")["kind"], "rich_editor");
    let builder = field("content");
    assert_eq!(builder["kind"], "builder");
    let blocks = builder["blocks"].as_array().unwrap();
    assert_eq!(
        blocks.iter().map(|block| block["name"].clone()).collect::<Vec<_>>(),
        [
            json!("heading"),
            json!("paragraph"),
            json!("call_to_action"),
            json!("image")
        ]
    );
    assert_eq!(blocks[2]["label"], "Call to action");
    assert_eq!(blocks[0]["icon"], "bars-3");
    assert_eq!(blocks[1]["schema"][0]["kind"], "rich_editor");
    assert_eq!(
        blocks[1]["schema"][0]["toolbarButtons"],
        json!(["bold", "italic", "link", "bulletList"])
    );
}

#[laravel::test]
async fn rich_text_is_cleaned_before_it_is_saved(app: Application) {
    let admin = admin().await;
    app.post("/admin/catalog/collections")
        .acting_as(&admin)
        .json(json!({
            "name": "Spring",
            "slug": "spring",
            "body": "<p onclick=\"steal()\">Fresh <strong>picks</strong><script>alert(1)</script> \
                     <a href=\"javascript:alert(1)\">here</a> <a href=\"https://example.com\">there</a></p>\
                     <img src=x onerror=alert(1)><h1>Big</h1>",
            "content": [
                { "type": "paragraph", "data": { "text": "<p>Hi<iframe src=\"https://evil.test\"></iframe></p>" } },
            ],
        }))
        .await
        .assert_redirect_to("/admin/catalog/collections");

    let body: Option<String> = laravel::db::table("collections")
        .filter(laravel::db::col("slug").eq("spring"))
        .value("body")
        .await
        .unwrap();
    let body = body.unwrap();
    assert!(body.contains("Fresh <strong>picks</strong>"), "{body}");
    for gone in ["onclick", "<script", "alert", "javascript:", "<img", "<h1"] {
        assert!(!body.contains(gone), "{gone} is left in {body}");
    }
    assert!(
        body.contains(r#"<a href="https://example.com" rel="noopener noreferrer nofollow">there</a>"#),
        "{body}"
    );
    assert_eq!(
        content("spring").await,
        json!([{ "type": "paragraph", "data": { "text": "<p>Hi</p>" } }])
    );

    // A rich editor with nothing but markup in it saves as empty.
    let spring = collection("spring").await;
    app.put(format!("/admin/catalog/collections/{spring}"))
        .acting_as(&admin)
        .json(json!({ "name": "Spring", "slug": "spring", "body": "<p><br></p>", "content": [] }))
        .await
        .assert_redirect_to("/admin/catalog/collections");
    app.assert_database_has("collections", json!({ "slug": "spring", "body": null }))
        .await;
}

#[laravel::test]
async fn builder_blocks_are_validated_with_their_own_fields(app: Application) {
    let admin = admin().await;
    let send = |content: serde_json::Value| {
        app.post("/admin/catalog/collections")
            .acting_as(&admin)
            .from("/admin/catalog/collections/create")
            .json(json!({ "name": "Spring", "slug": "spring", "content": content }))
            .header("X-Inertia", "true")
            .header("Accept", INERTIA_ACCEPT)
    };

    // Each block's fields have their own rules, keyed by the item's place in the list.
    send(json!([
        { "type": "heading", "data": { "text": "Welcome", "level": "h2" } },
        { "type": "call_to_action", "data": { "label": "", "url": "not a link" } },
        { "type": "heading", "data": { "text": "", "level": "h9" } },
    ]))
    .await
    .assert_redirect_back_with_errors(&[
        "content.1.data.label",
        "content.1.data.url",
        "content.2.data.text",
        "content.2.data.level",
    ]);
    // A block type the builder doesn't have.
    send(json!([{ "type": "video", "data": { "url": "https://example.com" } }]))
        .await
        .assert_redirect_back_with_errors(&["content.0"]);
    app.assert_database_missing("collections", json!({ "slug": "spring" }))
        .await;

    // Valid blocks save as `{type, data}` in order, keeping only each block's own fields.
    send(json!([
        { "type": "call_to_action", "data": { "label": "Shop", "url": "https://example.com", "extra": 1 }, "id": "x" },
        { "type": "heading", "data": { "text": "Welcome", "level": "h3" } },
    ]))
    .await
    .assert_redirect_to("/admin/catalog/collections");
    assert_eq!(
        content("spring").await,
        json!([
            { "type": "call_to_action", "data": { "label": "Shop", "url": "https://example.com" } },
            { "type": "heading", "data": { "text": "Welcome", "level": "h3" } },
        ])
    );
}

#[laravel::test]
async fn the_view_page_shows_rich_text_and_blocks(app: Application) {
    let admin = admin().await;
    let best = collection("best-sellers").await;
    let page = app
        .get(format!("/admin/catalog/collections/{best}"))
        .acting_as(&admin)
        .await;
    let inertia = page.assert_inertia();
    let fields = inertia.prop("infolist.fields").unwrap().as_array().unwrap().clone();
    let entry = |name: &str| fields.iter().find(|field| field["name"] == name).unwrap().clone();

    assert_eq!(entry("body")["entry"]["format"]["type"], "html");
    assert_eq!(entry("content")["entry"]["format"]["type"], "blocks");
    inertia
        .equals(
            "record.body",
            "<p>Our <em>most loved</em> gear, picked from last month's orders.</p>",
        )
        .equals("record.content.0.type", "heading")
        .equals("record.content.2.data.label", "Shop the collection");
}
