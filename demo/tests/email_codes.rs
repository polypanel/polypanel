//! Multi-factor codes sent by email: turned on from the profile, asked for after the password,
//! good once, for ten minutes, and sent at most three times every ten minutes.

use app::models::User;
use laravel::db::{Values, col};
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use polypanel::mfa::{self, EmailCodeEmail};

async fn user(email: &str) -> User {
    create!(User::factory() { email: email }).await.unwrap()
}

async fn with_email_codes(user: &User) {
    laravel::db::table("users")
        .filter(col("id").eq(user.id))
        .update(Values::new().set(mfa::EMAIL_COLUMN, true))
        .await
        .unwrap();
}

async fn email_codes_on(user: &User) -> bool {
    laravel::db::table("users")
        .filter(col("id").eq(user.id))
        .filter(col(mfa::EMAIL_COLUMN).eq(true))
        .exists()
        .await
        .unwrap()
}

async fn log_in(app: &Application, user: &User) -> TestResponse {
    let page = app.get("/admin/login").await;
    app.post("/admin/login")
        .with_cookies_from(&page)
        .json(json!({ "email": user.email, "password": "password" }))
        .await
}

/// The code in the last email sent.
fn last_code(mail: &mail::MailFake) -> String {
    mail.queued::<EmailCodeEmail>().last().unwrap().mailable().code.clone()
}

/// Answer the challenge with `code`, as the challenge page does.
async fn answer(app: &Application, login: &TestResponse, code: &str) -> TestResponse {
    app.post("/admin/login/challenge")
        .with_cookies_from(login)
        .json(json!({ "code": code }))
        .from("/admin/login/challenge")
        .header("X-Inertia", "true")
        .header("Accept", "text/html, application/xhtml+xml")
        .await
}

#[laravel::test]
async fn users_turn_on_email_codes_from_their_profile(app: Application) {
    let mail = mail::fake();
    let karim = user("karim@example.com").await;

    let profile = app.get("/admin/profile").acting_as(&karim).await;
    profile
        .assert_inertia()
        .equals("emailMfa.enabled", false)
        .equals("emailMfa.url", "/admin/profile/mfa/email")
        .equals("emailMfa.sendUrl", "/admin/profile/mfa/email/code");

    // A code is sent to the account's address, and turns email codes on.
    app.post("/admin/profile/mfa/email/code")
        .acting_as(&karim)
        .await
        .assert_redirect_to("/admin/profile");
    mail.assert_queued_times::<EmailCodeEmail>(1);
    let sent = mail.queued::<EmailCodeEmail>();
    assert!(sent[0].has_to("karim@example.com"));
    let code = last_code(&mail);
    assert_eq!(code.len(), 6);
    assert_eq!(sent[0].subject(), "Your PolyPanel Store sign-in code");
    assert!(sent[0].html().unwrap().contains(&code));
    assert!(sent[0].text().unwrap().contains(&code));

    app.post("/admin/profile/mfa/email")
        .acting_as(&karim)
        .json(json!({ "code": "000000" }))
        .await
        .assert_status(422)
        .assert_invalid(&["email_code"]);
    assert!(!email_codes_on(&karim).await);
    app.post("/admin/profile/mfa/email")
        .acting_as(&karim)
        .json(json!({ "code": code }))
        .await
        .assert_redirect_to("/admin/profile");
    assert!(email_codes_on(&karim).await);
    app.get("/admin/profile")
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("emailMfa.enabled", true);

    // Turning them off takes a new code: the first one is used up.
    app.delete("/admin/profile/mfa/email")
        .acting_as(&karim)
        .json(json!({ "code": code }))
        .await
        .assert_status(422)
        .assert_invalid(&["email_code"]);
    app.post("/admin/profile/mfa/email/code").acting_as(&karim).await;
    app.delete("/admin/profile/mfa/email")
        .acting_as(&karim)
        .json(json!({ "code": last_code(&mail) }))
        .await
        .assert_redirect_to("/admin/profile");
    assert!(!email_codes_on(&karim).await);

    // Panels without email codes have no such section, nor its routes.
    app.get("/workspace/profile")
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("emailMfa", serde_json::Value::Null);
    app.post("/workspace/profile/mfa/email/code")
        .acting_as(&karim)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn logging_in_sends_a_code_that_works_once(app: Application) {
    let mail = mail::fake();
    let karim = user("karim@example.com").await;
    with_email_codes(&karim).await;

    // The password is right: a code goes to the inbox, and the panel waits for it.
    let login = log_in(&app, &karim).await;
    login.assert_redirect_to("/admin/login/challenge");
    mail.assert_queued_times::<EmailCodeEmail>(1);
    app.get("/admin/products")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/admin/login/challenge");
    app.get("/admin/login/challenge")
        .with_cookies_from(&login)
        .await
        .assert_inertia()
        .component("PolyPanel/MfaChallenge")
        .equals("providers", json!({ "app": false, "email": true }))
        .equals("emailUrl", "/admin/login/challenge/email");

    answer(&app, &login, "000000")
        .await
        .assert_redirect_back_with_errors(&["code"]);
    let code = last_code(&mail);
    let passed = answer(&app, &login, &code).await;
    passed.assert_redirect_to("/admin");
    app.get("/admin/products").with_cookies_from(&passed).await.assert_ok();

    // The code is used up: the next login can't give it again.
    let again = log_in(&app, &karim).await;
    let second = last_code(&mail);
    if second != code {
        answer(&app, &again, &code)
            .await
            .assert_redirect_back_with_errors(&["code"]);
    }
    answer(&app, &again, &second).await.assert_redirect_to("/admin");
}

#[laravel::test]
async fn email_codes_expire_and_are_rate_limited(app: Application) {
    let mail = mail::fake();
    let karim = user("karim@example.com").await;
    with_email_codes(&karim).await;

    // A code lasts ten minutes.
    let login = log_in(&app, &karim).await;
    let code = last_code(&mail);
    app.travel(11.minutes());
    answer(&app, &login, &code)
        .await
        .assert_redirect_back_with_errors(&["code"]);

    // A new code replaces the old one; three codes go out in ten minutes, and no more. (The
    // login's code was sent more than ten minutes ago.)
    let mut first = String::new();
    for _ in 0..3 {
        app.post("/admin/login/challenge/email")
            .with_cookies_from(&login)
            .await
            .assert_redirect_to("/admin/login/challenge");
        if first.is_empty() {
            first = last_code(&mail);
        }
    }
    mail.assert_queued_times::<EmailCodeEmail>(4);
    app.post("/admin/login/challenge/email")
        .with_cookies_from(&login)
        .from("/admin/login/challenge")
        .header("X-Inertia", "true")
        .header("Accept", "text/html, application/xhtml+xml")
        .await
        .assert_redirect_back_with_errors(&["code"]);
    mail.assert_queued_times::<EmailCodeEmail>(4);
    let latest = last_code(&mail);
    if latest != first {
        answer(&app, &login, &first)
            .await
            .assert_redirect_back_with_errors(&["code"]);
    }

    // Guessing is limited too: five tries a minute, even with the right code after.
    for _ in 0..5 {
        answer(&app, &login, "000000").await;
    }
    answer(&app, &login, &latest)
        .await
        .assert_redirect_back_with_errors(&["code"]);
    app.travel(1.minutes());
    answer(&app, &login, &latest).await.assert_redirect_to("/admin");
}

#[laravel::test]
async fn users_with_an_app_and_email_codes_can_ask_for_an_email(app: Application) {
    let mail = mail::fake();
    let karim = user("karim@example.com").await;
    with_email_codes(&karim).await;
    let secret = mfa::generate_secret();
    laravel::db::table("users")
        .filter(col("id").eq(karim.id))
        .update(Values::new().set(mfa::SECRET_COLUMN, laravel::crypt::encrypt_string(&secret).unwrap()))
        .await
        .unwrap();

    // With an app, no email goes out until the user asks for one.
    let login = log_in(&app, &karim).await;
    login.assert_redirect_to("/admin/login/challenge");
    mail.assert_nothing_sent();
    app.get("/admin/login/challenge")
        .with_cookies_from(&login)
        .await
        .assert_inertia()
        .equals("providers", json!({ "app": true, "email": true }));
    app.post("/admin/login/challenge/email")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/admin/login/challenge");
    answer(&app, &login, &last_code(&mail))
        .await
        .assert_redirect_to("/admin");
}
