//! Safer saving: database transactions around saves and their hooks, unsaved changes alerts,
//! revealable passwords, and verifying a new email address before it's used.

use app::models::User;
use laravel::db::col;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use polypanel::EmailChangeEmail;

/// What Inertia's client sends with each visit, so validation errors redirect back.
const INERTIA_ACCEPT: &str = "text/html, application/xhtml+xml";

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

/// The path and query of an absolute URL from an email, to visit in a test.
fn path_of(url: &str) -> &str {
    &url[url.find("/admin").expect("a panel URL")..]
}

async fn coupon(code: &str) -> serde_json::Map<String, serde_json::Value> {
    laravel::db::table("coupons")
        .filter(col("code").eq(code))
        .first::<polypanel::record::Record>()
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("no coupon {code}"))
        .0
}

#[laravel::test]
async fn a_failing_hook_undoes_the_create(app: Application) {
    let admin = admin().await;
    let half = json!({ "code": "HALF", "discount": 50, "is_active": true });
    app.post("/admin/coupons")
        .acting_as(&admin)
        .json(half)
        .await
        .assert_redirect();
    app.assert_database_has("coupons", json!({ "code": "HALF", "discount": 50 }))
        .await;

    // The second big discount breaks the rule `after_create` checks: the insert is undone.
    app.post("/admin/coupons")
        .acting_as(&admin)
        .from("/admin/coupons")
        .json(json!({ "code": "SIXTY", "discount": 60, "is_active": true }))
        .header("X-PolyPanel-Modal", "1")
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["discount"]);
    app.assert_database_missing("coupons", json!({ "code": "SIXTY" })).await;

    // An inactive one is fine.
    app.post("/admin/coupons")
        .acting_as(&admin)
        .json(json!({ "code": "SIXTY", "discount": 60, "is_active": false }))
        .await
        .assert_redirect();
    app.assert_database_has("coupons", json!({ "code": "SIXTY", "is_active": false }))
        .await;
}

#[laravel::test]
async fn a_failing_hook_undoes_the_save(app: Application) {
    let admin = admin().await;
    app.post("/admin/coupons")
        .acting_as(&admin)
        .json(json!({ "code": "HALF", "discount": 50, "is_active": true }))
        .await
        .assert_redirect();

    let welcome = coupon("WELCOME10").await;
    let id = welcome["id"].clone();
    app.put(format!("/admin/coupons/{id}"))
        .acting_as(&admin)
        .from("/admin/coupons")
        .json(json!({ "code": "WELCOME10", "discount": 75, "is_active": true }))
        .header("X-PolyPanel-Modal", "1")
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["discount"]);
    // The update ran, then `after_save` failed: the row is as it was.
    assert_eq!(coupon("WELCOME10").await["discount"], welcome["discount"]);

    // Saving within the rule is kept.
    app.put(format!("/admin/coupons/{id}"))
        .acting_as(&admin)
        .json(json!({ "code": "WELCOME10", "discount": 20, "is_active": true }))
        .await
        .assert_redirect();
    assert_eq!(coupon("WELCOME10").await["discount"], json!(20));
}

#[laravel::test]
async fn pages_know_about_unsaved_changes_alerts(app: Application) {
    let admin = admin().await;
    app.get("/admin/products/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("panel.layout.unsavedChangesAlerts", true);
}

#[laravel::test]
async fn a_new_email_address_waits_for_its_link(app: Application) {
    let mail = mail::fake();
    let user = admin().await;

    let saved = app
        .put("/admin/profile")
        .acting_as(&user)
        .json(json!({ "name": "Panel Admin", "email": "panel@example.com" }))
        .await;
    saved.assert_redirect_to("/admin/profile");
    // The name changes now; the email waits.
    app.assert_database_has("users", json!({ "name": "Panel Admin", "email": "admin@example.com" }))
        .await;

    let sent = mail.queued::<EmailChangeEmail>();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].has_to("panel@example.com"));
    assert_eq!(sent[0].mailable().email, "panel@example.com");
    let link = sent[0].mailable().url.clone();

    // A changed address in the link breaks its signature.
    assert!(link.contains("/panel%40example.com/"));
    app.get(path_of(&link).replace("panel%40example.com", "thief%40example.com"))
        .acting_as(&user)
        .await
        .assert_status(403);
    // Someone else can't use it.
    let other = create!(User::factory() { email: "other@example.com" }).await.unwrap();
    app.get(path_of(&link)).acting_as(&other).await.assert_status(403);

    app.get(path_of(&link))
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/profile");
    app.assert_database_has("users", json!({ "name": "Panel Admin", "email": "panel@example.com" }))
        .await;

    // The link was for the old address: it doesn't work twice.
    let user = User::query()
        .filter(User::email.eq("panel@example.com"))
        .first()
        .await
        .unwrap()
        .unwrap();
    app.get(path_of(&link)).acting_as(&user).await.assert_status(403);
}

#[laravel::test]
async fn an_address_taken_meanwhile_is_not_used(app: Application) {
    let mail = mail::fake();
    let user = admin().await;
    app.put("/admin/profile")
        .acting_as(&user)
        .json(json!({ "name": "Admin", "email": "panel@example.com" }))
        .await
        .assert_redirect_to("/admin/profile");
    let link = mail.queued::<EmailChangeEmail>()[0].mailable().url.clone();

    create!(User::factory() { email: "panel@example.com" }).await.unwrap();
    app.get(path_of(&link))
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/profile");
    app.assert_database_has("users", json!({ "id": user.id, "email": "admin@example.com" }))
        .await;
}

#[laravel::test]
async fn keeping_the_same_address_sends_nothing(app: Application) {
    let mail = mail::fake();
    let user = admin().await;
    app.put("/admin/profile")
        .acting_as(&user)
        .json(json!({ "name": "Admin", "email": "ADMIN@example.com" }))
        .await
        .assert_redirect_to("/admin/profile");
    assert!(mail.queued::<EmailChangeEmail>().is_empty());
}
