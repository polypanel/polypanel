use app::models::User;
use laravel::auth::{ResetPasswordEmail, VerificationEmail};
use laravel::mail;
use laravel::testing::prelude::*;

/// What Inertia's client sends with each visit, so validation errors redirect back.
const INERTIA_ACCEPT: &str = "text/html, application/xhtml+xml";

/// The path and query of an absolute URL from an email, to visit in a test.
fn path_of(url: &str) -> &str {
    &url[url.find("/admin").expect("a panel URL")..]
}

#[laravel::test]
async fn the_login_page_links_to_registration_and_password_reset(app: Application) {
    app.get("/admin/login")
        .await
        .assert_inertia()
        .component("PolyPanel/Login")
        .equals("registerUrl", "/admin/register")
        .equals("passwordRequestUrl", "/admin/forgot-password");
}

#[laravel::test]
async fn guests_register_sign_in_and_verify_their_email(app: Application) {
    let mail = mail::fake();

    let page = app.get("/admin/register").await;
    page.assert_inertia()
        .component("PolyPanel/Register")
        .equals("registerUrl", "/admin/register")
        .equals("loginUrl", "/admin/login");

    // The email must be new, and the password confirmed.
    let taken = User::factory().create().await.unwrap();
    app.post("/admin/register")
        .from("/admin/register")
        .with_cookies_from(&page)
        .json(json!({
            "name": "Layla",
            "email": taken.email,
            "password": "secret-password",
            "password_confirmation": "something-else",
        }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["email"]);
    app.post("/admin/register")
        .from("/admin/register")
        .with_cookies_from(&page)
        .json(json!({
            "name": "Layla",
            "email": "layla@example.com",
            "password": "secret-password",
            "password_confirmation": "something-else",
        }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["password"]);

    let registered = app
        .post("/admin/register")
        .with_cookies_from(&page)
        .json(json!({
            "name": "Layla",
            "email": "layla@example.com",
            "password": "secret-password",
            "password_confirmation": "secret-password",
        }))
        .await;
    registered.assert_redirect_to("/admin/email-verification/prompt");
    app.assert_database_has(
        "users",
        json!({ "name": "Layla", "email": "layla@example.com", "email_verified_at": null }),
    )
    .await;

    // Signed in but unverified: the panel waits for the link, and JSON requests get a 403.
    app.get("/admin/products")
        .with_cookies_from(&registered)
        .await
        .assert_redirect_to("/admin/email-verification/prompt");
    app.get("/admin/products")
        .with_cookies_from(&registered)
        .header("Accept", "application/json")
        .await
        .assert_status(403);
    app.get("/admin/email-verification/prompt")
        .with_cookies_from(&registered)
        .await
        .assert_inertia()
        .component("PolyPanel/EmailVerificationPrompt")
        .equals("email", "layla@example.com")
        .equals("sendUrl", "/admin/email-verification/send");

    let sent = mail.queued::<VerificationEmail>();
    assert_eq!(sent.len(), 1);
    let link = sent[0].mailable().url.clone();
    assert!(sent[0].has_to("layla@example.com"));

    // A changed link is refused.
    app.get(path_of(&link).replace("/verify/", "/verify/9"))
        .with_cookies_from(&registered)
        .await
        .assert_status(403);

    app.get(path_of(&link))
        .with_cookies_from(&registered)
        .await
        .assert_redirect_to("/admin");
    app.assert_database_missing(
        "users",
        json!({ "email": "layla@example.com", "email_verified_at": null }),
    )
    .await;
    app.get("/admin/products")
        .with_cookies_from(&registered)
        .await
        .assert_ok();
    app.get("/admin/email-verification/prompt")
        .with_cookies_from(&registered)
        .await
        .assert_redirect_to("/admin");
}

#[laravel::test]
async fn unverified_users_can_ask_for_another_link_or_sign_out(app: Application) {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await.unwrap();

    app.get("/admin")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/email-verification/prompt");
    app.post("/admin/email-verification/send")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/email-verification/prompt");
    mail.assert_queued_times::<VerificationEmail>(1);

    // The link only works for the user it was sent to.
    let link = mail.queued::<VerificationEmail>()[0].mailable().url.clone();
    let other = User::factory().unverified().create().await.unwrap();
    app.get(path_of(&link)).acting_as(&other).await.assert_status(403);

    app.post("/admin/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/login");
}

#[laravel::test]
async fn verified_users_never_see_the_prompt(app: Application) {
    let user = User::factory().create().await.unwrap();
    app.get("/admin/email-verification/prompt")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin");
    app.get("/admin/register")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin");
}

#[laravel::test]
async fn a_forgotten_password_is_reset_with_the_emailed_link(app: Application) {
    let mail = mail::fake();
    let user = User::factory().create().await.unwrap();

    app.get("/admin/forgot-password")
        .await
        .assert_inertia()
        .component("PolyPanel/RequestPasswordReset")
        .equals("requestUrl", "/admin/forgot-password");

    // Unknown addresses get the same answer, and no email.
    app.post("/admin/forgot-password")
        .json(json!({ "email": "nobody@example.com" }))
        .await
        .assert_redirect_to("/admin/forgot-password");
    mail.assert_nothing_sent();

    let page = app.get("/admin/forgot-password").await;
    app.post("/admin/forgot-password")
        .with_cookies_from(&page)
        .json(json!({ "email": user.email }))
        .await
        .assert_redirect_to("/admin/forgot-password");
    let sent = mail.queued::<ResetPasswordEmail>();
    assert_eq!(sent.len(), 1);
    let ResetPasswordEmail { url, token } = sent[0].mailable().clone();

    app.get(path_of(&url))
        .await
        .assert_inertia()
        .component("PolyPanel/ResetPassword")
        .equals("token", token.as_str())
        .equals("email", user.email.as_str())
        .equals("resetUrl", "/admin/reset-password");

    // A wrong token, or a password that isn't confirmed, changes nothing.
    app.post("/admin/reset-password")
        .from(path_of(&url))
        .with_cookies_from(&page)
        .json(json!({
            "token": "not-the-token",
            "email": user.email,
            "password": "brand-new-password",
            "password_confirmation": "brand-new-password",
        }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["email"]);
    app.post("/admin/reset-password")
        .from(path_of(&url))
        .with_cookies_from(&page)
        .json(json!({
            "token": token,
            "email": user.email,
            "password": "brand-new-password",
            "password_confirmation": "different",
        }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["password"]);

    app.post("/admin/reset-password")
        .with_cookies_from(&page)
        .json(json!({
            "token": token,
            "email": user.email,
            "password": "brand-new-password",
            "password_confirmation": "brand-new-password",
        }))
        .await
        .assert_redirect_to("/admin/login");

    app.post("/admin/login")
        .json(json!({ "email": user.email, "password": "brand-new-password" }))
        .await
        .assert_redirect_to("/admin");

    // The link works once.
    app.post("/admin/reset-password")
        .from(path_of(&url))
        .json(json!({
            "token": token,
            "email": user.email,
            "password": "another-password",
            "password_confirmation": "another-password",
        }))
        .header("X-Inertia", "true")
        .header("Accept", INERTIA_ACCEPT)
        .await
        .assert_redirect_back_with_errors(&["email"]);
}
