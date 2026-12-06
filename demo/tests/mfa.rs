use app::models::User;
use laravel::db::{Values, col};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use polypanel::mfa;
use polypanel::record::Record;

async fn user(email: &str) -> User {
    create!(User::factory() { email: email }).await.unwrap()
}

/// Give `user` an authenticator app, and answer its secret.
async fn with_app(user: &User) -> String {
    let secret = mfa::generate_secret();
    laravel::db::table("users")
        .filter(col("id").eq(user.id))
        .update(Values::new().set(mfa::SECRET_COLUMN, laravel::crypt::encrypt_string(&secret).unwrap()))
        .await
        .unwrap();
    secret
}

async fn stored(user: &User, column: &str) -> serde_json::Value {
    laravel::db::table("users")
        .filter(col("id").eq(user.id))
        .first::<Record>()
        .await
        .unwrap()
        .unwrap()
        .0[column]
        .clone()
}

/// Log in at `/admin/login` with the password, and answer the response.
async fn log_in(app: &Application, user: &User, remember: bool) -> TestResponse {
    let page = app.get("/admin/login").await;
    app.post("/admin/login")
        .with_cookies_from(&page)
        .json(json!({ "email": user.email, "password": "password", "remember": remember }))
        .await
}

#[laravel::test]
async fn users_set_up_an_app_from_their_profile(app: Application) {
    let karim = user("karim@example.com").await;

    let profile = app.get("/admin/profile").acting_as(&karim).await;
    let inertia = profile.assert_inertia();
    inertia
        .equals("mfa.enabled", false)
        .equals("mfa.required", false)
        .equals("mfa.url", "/admin/profile/mfa");
    let setup = inertia.prop("mfa.setup").unwrap().clone();
    let secret = setup["secret"].as_str().unwrap().to_owned();
    assert_eq!(secret.len(), 32);
    assert!(
        setup["uri"]
            .as_str()
            .unwrap()
            .starts_with("otpauth://totp/PolyPanel%20Store:karim%40example.com?secret=")
    );
    assert!(setup["qrCode"].as_str().unwrap().contains("<svg"));

    // The page keeps the same secret until it is saved.
    let again = app
        .get("/admin/profile")
        .acting_as(&karim)
        .with_cookies_from(&profile)
        .await;
    again.assert_inertia().equals("mfa.setup.secret", secret.as_str());

    // A wrong code saves nothing.
    app.post("/admin/profile/mfa")
        .acting_as(&karim)
        .with_cookies_from(&profile)
        .json(json!({ "code": "000000" }))
        .from("/admin/profile")
        .header("X-Inertia", "true")
        .header("Accept", "text/html, application/xhtml+xml")
        .await
        .assert_redirect_back_with_errors(&["code"]);
    assert!(stored(&karim, mfa::SECRET_COLUMN).await.is_null());

    let enabled = app
        .post("/admin/profile/mfa")
        .acting_as(&karim)
        .with_cookies_from(&profile)
        .json(json!({ "code": mfa::current_code(&secret) }))
        .await;
    enabled.assert_redirect_to("/admin/profile");

    // The secret is stored encrypted, and the recovery codes are shown once.
    let column = stored(&karim, mfa::SECRET_COLUMN).await;
    assert_ne!(column, secret.as_str());
    assert_eq!(
        laravel::crypt::decrypt_string(column.as_str().unwrap()).unwrap(),
        secret
    );
    let shown = app
        .get("/admin/profile")
        .acting_as(&karim)
        .with_cookies_from(&enabled)
        .await;
    let inertia = shown.assert_inertia();
    inertia
        .equals("mfa.enabled", true)
        .equals("mfa.setup", serde_json::Value::Null)
        .equals("mfa.recoveryCodesLeft", 8)
        .flash("polypanel.message", "Authenticator app enabled.");
    let codes = inertia.prop("mfa.recoveryCodes").unwrap().as_array().unwrap().clone();
    assert_eq!(codes.len(), 8);
    assert!(
        !stored(&karim, mfa::RECOVERY_CODES_COLUMN)
            .await
            .as_str()
            .unwrap()
            .contains(codes[0].as_str().unwrap())
    );
    app.get("/admin/profile")
        .acting_as(&karim)
        .with_cookies_from(&shown)
        .await
        .assert_inertia()
        .equals("mfa.recoveryCodes", serde_json::Value::Null);

    // Panels without multi-factor authentication have no such section.
    app.get("/workspace/profile")
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("mfa", serde_json::Value::Null);
}

#[laravel::test]
async fn logging_in_asks_for_a_code_after_the_password(app: Application) {
    let karim = user("karim@example.com").await;
    let secret = with_app(&karim).await;

    let login = log_in(&app, &karim, false).await;
    login.assert_redirect_to("/admin/login/challenge");

    // Until the code is given, every panel sends the user to the challenge.
    for url in ["/admin", "/admin/products", "/support/customers", "/workspace"] {
        app.get(url)
            .with_cookies_from(&login)
            .await
            .assert_redirect_to("/admin/login/challenge");
    }
    app.get("/admin/notifications")
        .with_cookies_from(&login)
        .header("Accept", "application/json")
        .await
        .assert_status(401);
    app.get("/admin/login")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/admin");

    let challenge = app.get("/admin/login/challenge").with_cookies_from(&login).await;
    challenge
        .assert_inertia()
        .component("PolyPanel/MfaChallenge")
        .equals("challengeUrl", "/admin/login/challenge")
        .equals("logoutUrl", "/admin/logout");

    app.post("/admin/login/challenge")
        .with_cookies_from(&login)
        .json(json!({ "code": "123456" }))
        .from("/admin/login/challenge")
        .header("X-Inertia", "true")
        .header("Accept", "text/html, application/xhtml+xml")
        .await
        .assert_redirect_back_with_errors(&["code"]);

    let passed = app
        .post("/admin/login/challenge")
        .with_cookies_from(&login)
        .json(json!({ "code": mfa::current_code(&secret) }))
        .await;
    passed.assert_redirect_to("/admin");
    app.get("/admin/products").with_cookies_from(&passed).await.assert_ok();

    // Without a pending login there is nothing to answer.
    app.get("/admin/login/challenge")
        .await
        .assert_redirect_to("/admin/login");
    app.get("/admin/login/challenge")
        .with_cookies_from(&passed)
        .await
        .assert_redirect_to("/admin/login");

    // The same code doesn't work twice.
    let second = log_in(&app, &karim, false).await;
    app.post("/admin/login/challenge")
        .with_cookies_from(&second)
        .json(json!({ "code": mfa::current_code(&secret) }))
        .from("/admin/login/challenge")
        .header("X-Inertia", "true")
        .header("Accept", "text/html, application/xhtml+xml")
        .await
        .assert_redirect_back_with_errors(&["code"]);

    // Users without an app log in with their password alone.
    let plain = user("plain@example.com").await;
    log_in(&app, &plain, false).await.assert_redirect_to("/admin");
}

#[laravel::test]
async fn recovery_codes_sign_in_once_each(app: Application) {
    let karim = user("karim@example.com").await;
    let profile = app.get("/admin/profile").acting_as(&karim).await;
    let secret = profile
        .assert_inertia()
        .prop("mfa.setup.secret")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();
    let enabled = app
        .post("/admin/profile/mfa")
        .acting_as(&karim)
        .with_cookies_from(&profile)
        .json(json!({ "code": mfa::current_code(&secret) }))
        .await;
    let shown = app
        .get("/admin/profile")
        .acting_as(&karim)
        .with_cookies_from(&enabled)
        .await;
    let codes = shown.assert_inertia().prop("mfa.recoveryCodes").unwrap().clone();
    let code = codes[0].as_str().unwrap().to_owned();

    let login = log_in(&app, &karim, false).await;
    app.post("/admin/login/challenge")
        .with_cookies_from(&login)
        .json(json!({ "code": code.to_uppercase() }))
        .await
        .assert_redirect_to("/admin");
    app.get("/admin/profile")
        .acting_as(&karim)
        .await
        .assert_inertia()
        .equals("mfa.recoveryCodesLeft", 7);

    let again = log_in(&app, &karim, false).await;
    app.post("/admin/login/challenge")
        .with_cookies_from(&again)
        .json(json!({ "code": code }))
        .from("/admin/login/challenge")
        .header("X-Inertia", "true")
        .header("Accept", "text/html, application/xhtml+xml")
        .await
        .assert_redirect_back_with_errors(&["code"]);
}

#[laravel::test]
async fn the_challenge_allows_five_tries_a_minute(app: Application) {
    let karim = user("karim@example.com").await;
    let secret = with_app(&karim).await;
    let login = log_in(&app, &karim, false).await;
    for _ in 0..5 {
        app.post("/admin/login/challenge")
            .with_cookies_from(&login)
            .json(json!({ "code": "111111" }))
            .from("/admin/login/challenge")
            .header("X-Inertia", "true")
            .header("Accept", "text/html, application/xhtml+xml")
            .await;
    }
    let blocked = app
        .post("/admin/login/challenge")
        .with_cookies_from(&login)
        .json(json!({ "code": mfa::current_code(&secret) }))
        .from("/admin/login/challenge")
        .header("Accept", "text/html, application/xhtml+xml")
        .await;
    blocked.assert_redirect_to("/admin/login/challenge");
    app.get("/admin")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/admin/login/challenge");

    // Signing out is always open.
    app.post("/admin/logout")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/admin/login");
}

#[laravel::test]
async fn the_remember_cookie_waits_for_the_code(app: Application) {
    let karim = user("karim@example.com").await;
    let secret = with_app(&karim).await;

    let login = log_in(&app, &karim, true).await;
    login.assert_cookie_missing("remember_web");
    let passed = app
        .post("/admin/login/challenge")
        .with_cookies_from(&login)
        .json(json!({ "code": mfa::current_code(&secret) }))
        .await;
    passed.assert_cookie_present("remember_web");

    // Without an app, remembering works at once.
    let plain = user("plain@example.com").await;
    log_in(&app, &plain, true).await.assert_cookie_present("remember_web");
}

#[laravel::test]
async fn users_replace_recovery_codes_or_turn_the_app_off(app: Application) {
    let karim = user("karim@example.com").await;
    let secret = with_app(&karim).await;

    app.post("/admin/profile/mfa/recovery-codes")
        .acting_as(&karim)
        .json(json!({ "code": "999999" }))
        .from("/admin/profile")
        .header("X-Inertia", "true")
        .header("Accept", "text/html, application/xhtml+xml")
        .await
        .assert_redirect_back_with_errors(&["recovery_code"]);
    let replaced = app
        .post("/admin/profile/mfa/recovery-codes")
        .acting_as(&karim)
        .json(json!({ "code": mfa::current_code(&secret) }))
        .await;
    replaced.assert_redirect_to("/admin/profile");
    let page = app
        .get("/admin/profile")
        .acting_as(&karim)
        .with_cookies_from(&replaced)
        .await;
    let inertia = page.assert_inertia();
    inertia.equals("mfa.recoveryCodesLeft", 8);
    let code = inertia
        .prop("mfa.recoveryCodes.0")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();

    // Turning it off takes a code too; the one just used doesn't count again.
    app.delete("/admin/profile/mfa")
        .acting_as(&karim)
        .json(json!({ "code": mfa::current_code(&secret) }))
        .from("/admin/profile")
        .header("X-Inertia", "true")
        .header("Accept", "text/html, application/xhtml+xml")
        .await
        .assert_redirect_back_with_errors(&["disable_code"]);
    app.delete("/admin/profile/mfa")
        .acting_as(&karim)
        .json(json!({ "code": code }))
        .await
        .assert_redirect_to("/admin/profile");
    assert!(stored(&karim, mfa::SECRET_COLUMN).await.is_null());
    log_in(&app, &karim, false).await.assert_redirect_to("/admin");
}

#[laravel::test]
async fn a_panel_can_require_an_app(app: Application) {
    let staff = user("agent@example.com").await;

    // The support panel sends staff without an app to their profile, which stays open.
    let response = app.get("/support/customers").acting_as(&staff).await;
    response.assert_redirect_to("/support/profile");
    let profile = app
        .get("/support/profile")
        .acting_as(&staff)
        .with_cookies_from(&response)
        .await;
    profile
        .assert_inertia()
        .equals("mfa.required", true)
        .flash("polypanel.message", "Set up an authenticator app to continue.");
    app.get("/support/notifications")
        .acting_as(&staff)
        .header("Accept", "application/json")
        .await
        .assert_forbidden();

    // Once they have one, the panel opens, and they can't turn it off there.
    let secret = with_app(&staff).await;
    app.get("/support/customers").acting_as(&staff).await.assert_ok();
    app.delete("/support/profile/mfa")
        .acting_as(&staff)
        .json(json!({ "code": mfa::current_code(&secret) }))
        .await
        .assert_forbidden();
}
