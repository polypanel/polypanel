//! Registration, password reset by email, and email verification, enabled with
//! [`PanelBuilder::registration`](crate::panel::PanelBuilder::registration),
//! [`password_reset`](crate::panel::PanelBuilder::password_reset), and
//! [`email_verification`](crate::panel::PanelBuilder::email_verification).

use std::time::Duration;

use laravel::auth::{Auth, Authenticatable, Passwords, ResetPasswordEmail, VerificationEmail};
use laravel::db::{Values, col};
use laravel::hash::Password;
use laravel::http::{Middleware, Next, Response};
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::prelude::*;
use laravel::routing::Router;
use laravel::validation::{InvalidInput, Rule, Rules};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::auth::Viewer;
use crate::login::guest_panel;
use crate::panel::{CurrentPanel, Panel};
use crate::record::{self, Record};

/// How long an email verification link works.
const VERIFICATION_LIFETIME: Duration = Duration::from_secs(60 * 60);

pub(crate) fn registration_routes<U: Authenticatable + Serialize + Send + Sync + 'static>(route: &mut Router) {
    route.get("/register", show_registration);
    route.post("/register", register::<U>);
}

pub(crate) fn password_reset_routes<U: Authenticatable + Serialize + Send + Sync + 'static>(route: &mut Router) {
    route.get("/forgot-password", show_password_request);
    route.post("/forgot-password", send_reset_link::<U>);
    route.get("/reset-password/{token}", show_password_reset);
    route.post("/reset-password", reset_password::<U>);
}

pub(crate) fn email_verification_routes<U: Authenticatable + Serialize + Send + Sync + 'static>(route: &mut Router) {
    route.get("/email-verification/prompt", show_verification_prompt);
    route.post("/email-verification/send", send_verification_link::<U>);
    route.get("/email-verification/verify/{id}/{hash}", verify_email);
}

fn text(input: &Map<String, Value>, name: &str) -> String {
    input.get(name).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// Fails with a translated error on `password` when `password_confirmation` doesn't match it.
fn check_confirmation(panel: &Panel, locale: &str, input: &Map<String, Value>) -> laravel::Result<()> {
    if input.get("password_confirmation") == input.get("password") {
        return Ok(());
    }
    let message = panel.translate(locale, "The password confirmation does not match.", &[]);
    Err(InvalidInput::new().with("password", message).into())
}

fn notify(panel: &Panel, locale: &str, kind: &str, message: &str) -> laravel::Result<()> {
    inertia::flash(
        "polypanel",
        json!({ "type": kind, "message": panel.translate(locale, message, &[]) }),
    )
}

/// Sends signed-in users who open a guest page to the panel.
async fn signed_in(panel: &Panel, request: &Request) -> laravel::Result<Option<Response>> {
    Ok(request
        .authenticated()
        .await?
        .then(|| Response::new(Redirect::to(panel.path().to_owned()))))
}

/// `GET /{panel}/register`
pub async fn show_registration(panel: CurrentPanel, request: Request) -> laravel::Result<Response> {
    if let Some(home) = signed_in(&panel, &request).await? {
        return Ok(home);
    }
    Ok(Response::new(inertia::render(
        "PolyPanel/Register",
        props! {
            panel => guest_panel(&panel, &request, "register"),
            registerUrl => panel.url(&["register"]),
            loginUrl => panel.url(&["login"]),
        },
    )))
}

/// `POST /{panel}/register`: save the new user, sign them in, and send them a verification link
/// when the panel verifies email addresses.
pub async fn register<U: Authenticatable + Serialize + Send + Sync + 'static>(
    panel: CurrentPanel,
    auth: Auth<U>,
    request: Request,
) -> laravel::Result<Redirect> {
    let table = panel.user_table().to_owned();
    let locale = panel.locale_for(&request);
    let input: Map<String, Value> = request.parse()?;
    Rules::new()
        .field("name", vec![Rule::required(), Rule::max_length(255)])
        .field(
            "email",
            vec![
                Rule::required(),
                Rule::email(),
                Rule::max_length(255),
                Rule::unique_in::<String>(table.clone(), "email").into(),
            ],
        )
        .field("password", vec![Rule::required(), Rule::min_length(8)])
        .validate(&input)
        .await?;
    check_confirmation(&panel, &locale, &input)?;

    let (email, password) = (text(&input, "email"), text(&input, "password"));
    let hash = laravel::hash::make(&password).await?;
    let mut values = Values::new()
        .set("name", text(&input, "name"))
        .set("email", email.clone())
        .set("password", hash.as_ref().to_owned());
    let columns = laravel::db::default_connection()?
        .schema()
        .columns(table.clone())
        .await?;
    for stamp in ["created_at", "updated_at"] {
        if columns.iter().any(|column| column.name == stamp) {
            values = values.set(stamp, record::now());
        }
    }
    record::table(&table).insert(values).await?;

    let user = auth.attempt(&email, &Password::from(password)).await?;
    if panel.has_email_verification() {
        send_verification::<U>(&user, &email)?.await?;
        return Ok(Redirect::to(panel.url(&["email-verification", "prompt"])));
    }
    Ok(Redirect::to(panel.path().to_owned()))
}

/// `GET /{panel}/forgot-password`
pub async fn show_password_request(panel: CurrentPanel, request: Request) -> laravel::Result<Response> {
    if let Some(home) = signed_in(&panel, &request).await? {
        return Ok(home);
    }
    Ok(Response::new(inertia::render(
        "PolyPanel/RequestPasswordReset",
        props! {
            panel => guest_panel(&panel, &request, "password-reset"),
            requestUrl => panel.url(&["forgot-password"]),
            loginUrl => panel.url(&["login"]),
        },
    )))
}

/// `POST /{panel}/forgot-password`: email a reset link, if the address has an account. The
/// answer is the same either way, so it doesn't reveal who has one.
pub async fn send_reset_link<U: Authenticatable + Serialize + Send + Sync + 'static>(
    panel: CurrentPanel,
    passwords: Passwords<U>,
    request: Request,
) -> laravel::Result<Redirect> {
    let locale = panel.locale_for(&request);
    let input: Map<String, Value> = request.parse()?;
    Rules::new()
        .field("email", vec![Rule::required(), Rule::email()])
        .validate(&input)
        .await?;
    let email = text(&input, "email");

    passwords
        .send_reset_link_with(&email, async |_user, token| {
            let url = laravel::url::route(
                show_password_reset,
                [("token", token.as_str()), ("email", email.as_str())],
            )?;
            mail::to(email.as_str()).queue(ResetPasswordEmail { url, token }).await
        })
        .await?;

    notify(
        &panel,
        &locale,
        "success",
        "If that email address has an account, we've sent it a link to reset the password.",
    )?;
    Ok(Redirect::to(panel.url(&["forgot-password"])))
}

#[laravel::query]
struct ResetQuery {
    #[default]
    email: String,
}

/// `GET /{panel}/reset-password/{token}?email=…`, which reset emails link to.
pub async fn show_password_reset(panel: CurrentPanel, request: Request) -> laravel::Result<Page> {
    let token = request.route("token").unwrap_or_default().to_owned();
    let query: ResetQuery = request.query().await?;
    Ok(inertia::render(
        "PolyPanel/ResetPassword",
        props! {
            panel => guest_panel(&panel, &request, "password-reset"),
            token => token,
            email => query.email,
            resetUrl => panel.url(&["reset-password"]),
            loginUrl => panel.url(&["login"]),
        },
    ))
}

/// `POST /{panel}/reset-password`: choose a new password with the token from the email, then
/// sign in with it.
pub async fn reset_password<U: Authenticatable + Serialize + Send + Sync + 'static>(
    panel: CurrentPanel,
    passwords: Passwords<U>,
    request: Request,
) -> laravel::Result<Redirect> {
    let locale = panel.locale_for(&request);
    let input: Map<String, Value> = request.parse()?;
    Rules::new()
        .field("token", vec![Rule::required()])
        .field("email", vec![Rule::required(), Rule::email()])
        .field("password", vec![Rule::required(), Rule::min_length(8)])
        .validate(&input)
        .await?;
    check_confirmation(&panel, &locale, &input)?;

    let password = Password::from(text(&input, "password"));
    if let Err(error) = passwords
        .reset(&text(&input, "email"), &text(&input, "token"), &password)
        .await
    {
        if error.downcast_ref::<InvalidInput>().is_some() {
            let message = panel.translate(&locale, "This password reset link is invalid or has expired.", &[]);
            return Err(InvalidInput::new().with("email", message).into());
        }
        return Err(error);
    }

    notify(
        &panel,
        &locale,
        "success",
        "Your password has been reset. Sign in with your new password.",
    )?;
    Ok(Redirect::to(panel.url(&["login"])))
}

/// The `{hash}` in a verification link: the SHA-256 of the email address, in hex, so a link stops
/// working once the user's address changes. The link's signature prevents forgery.
fn email_hash(email: &str) -> String {
    Sha256::digest(email.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Queues the email with a link that verifies `email` for `user`.
fn send_verification<U: Authenticatable + Serialize + Send + Sync + 'static>(
    user: &U,
    email: &str,
) -> laravel::Result<impl Future<Output = laravel::Result<()>> + use<U>> {
    let id = match serde_json::to_value(user.auth_id())? {
        Value::String(id) => id,
        id => id.to_string(),
    };
    let url = laravel::url::temporary_signed_route(
        verify_email,
        VERIFICATION_LIFETIME,
        [("id", id), ("hash", email_hash(email))],
    )?;
    let email = email.to_owned();
    Ok(async move { mail::to(email.as_str()).queue(VerificationEmail { url }).await })
}

/// The email with the link that moves an account to a new address, sent to that address.
#[derive(Debug, Clone)]
pub struct EmailChangeEmail {
    /// The link that confirms the new address.
    pub url: String,
    /// The new address.
    pub email: String,
}

impl mail::Mailable for EmailChangeEmail {
    fn build(&self) -> laravel::Result<mail::Message> {
        let minutes = VERIFICATION_LIFETIME.as_secs() / 60;
        let url = html_escape(&self.url);
        let email = html_escape(&self.email);
        Ok(mail::Message::new()
            .subject("Confirm your new email address")
            .html(format!(
                "<p>Someone asked to use {email} for their account. If it was you, confirm it:</p>\
                 <p><a href=\"{url}\">Confirm my new email address</a></p>\
                 <p>The link works for {minutes} minutes. If it wasn't you, ignore this email: \
                 nothing changes.</p>"
            ))
            .text(format!(
                "Someone asked to use {} for their account. If it was you, confirm it:\n\n{}\n\n\
                 The link works for {minutes} minutes. If it wasn't you, ignore this email: nothing changes.",
                self.email, self.url
            )))
    }
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Queues the email with a link that moves `user` from `current` to `new`. The link is signed,
/// expires, and only works while the account still has the address it was sent from.
pub(crate) fn send_email_change<U: Authenticatable + Serialize + Send + Sync + 'static>(
    user: &U,
    current: &str,
    new: &str,
) -> laravel::Result<impl Future<Output = laravel::Result<()>> + use<U>> {
    let id = match serde_json::to_value(user.auth_id())? {
        Value::String(id) => id,
        id => id.to_string(),
    };
    let url = laravel::url::temporary_signed_route(
        change_email,
        VERIFICATION_LIFETIME,
        [("id", id), ("email", new.to_owned()), ("hash", email_hash(current))],
    )?;
    let email = new.to_owned();
    Ok(async move {
        mail::to(email.as_str())
            .queue(EmailChangeEmail {
                url,
                email: email.clone(),
            })
            .await
    })
}

/// `GET /{panel}/profile/email/{id}/{email}/{hash}`, which email change links lead to: the link
/// must be signed, unexpired, for the signed-in user, and sent from their current address.
pub async fn change_email(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    request
        .validate_signature(&[])
        .map_err(|invalid| laravel::Error::new(403, invalid))?;
    let locale = panel.locale_for(&request);
    let viewer = panel.viewer(&request).await?;
    let id = match &viewer.id {
        Some(Value::String(id)) => id.clone(),
        Some(id) => id.to_string(),
        None => return Err(laravel::abort(401)),
    };
    let hash = email_hash(viewer.email().unwrap_or_default());
    if request.route("id") != Some(id.as_str()) || request.route("hash") != Some(hash.as_str()) {
        return Err(laravel::abort(403));
    }
    let email = request.route("email").or_abort(404)?.to_owned();
    let key = viewer.id.as_ref().and_then(record::key_value).or_abort(403)?;

    // Someone may have taken the address since the link was sent.
    let taken = record::table(panel.user_table())
        .filter(col("email").eq(email.clone()))
        .filter(col(panel.user_key()).ne(key.clone()))
        .count()
        .await?
        > 0;
    if taken {
        notify(&panel, &locale, "danger", "That email address is already taken.")?;
        return Ok(Redirect::to(panel.url(&["profile"])));
    }

    let mut values = Values::new().set("email", email);
    if panel.has_email_verification() {
        values = values.set("email_verified_at", record::now());
    }
    record::table(panel.user_table())
        .filter(col(panel.user_key()).eq(key))
        .update(values)
        .await?;
    notify(&panel, &locale, "success", "Your email address is changed.")?;
    Ok(Redirect::to(panel.url(&["profile"])))
}

/// Whether the viewer's `email_verified_at` is set in the panel's users table.
pub(crate) async fn is_verified(panel: &Panel, viewer: &Viewer) -> laravel::Result<bool> {
    let Some(key) = viewer.id.as_ref().and_then(record::key_value) else {
        return Ok(false);
    };
    let row = record::table(panel.user_table())
        .filter(col(panel.user_key()).eq(key))
        .select([col("email_verified_at")])
        .first::<Record>()
        .await?;
    Ok(row
        .and_then(|row| row.0.get("email_verified_at").cloned())
        .is_some_and(|value| !value.is_null()))
}

/// Sends users who haven't verified their email address to the verification prompt, and answers
/// `403` to JSON requests.
pub(crate) struct PanelVerified {
    pub panel: Panel,
}

impl Middleware for PanelVerified {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let viewer = self.panel.viewer(&request).await?;
        if is_verified(&self.panel, &viewer).await? {
            return Ok(next.run(request).await);
        }
        if request.expects_json() {
            return Err(laravel::abort(403));
        }
        Ok(Response::new(Redirect::to(
            self.panel.url(&["email-verification", "prompt"]),
        )))
    }
}

/// Answers `403` to logged-in users the panel's [`can_access`](crate::PanelBuilder::can_access)
/// turns away.
pub(crate) struct PanelAccess {
    pub panel: Panel,
}

impl Middleware for PanelAccess {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let viewer = self.panel.viewer(&request).await?;
        if !self.panel.can_access(&viewer) {
            return Err(laravel::abort(403));
        }
        Ok(next.run(request).await)
    }
}

/// `GET /{panel}/email-verification/prompt`
pub async fn show_verification_prompt(panel: CurrentPanel, request: Request) -> laravel::Result<Response> {
    let viewer = panel.viewer(&request).await?;
    if is_verified(&panel, &viewer).await? {
        return Ok(Response::new(Redirect::to(panel.path().to_owned())));
    }
    Ok(Response::new(inertia::render(
        "PolyPanel/EmailVerificationPrompt",
        props! {
            panel => guest_panel(&panel, &request, "email-verification"),
            email => viewer.email(),
            sendUrl => panel.url(&["email-verification", "send"]),
            logoutUrl => panel.url(&["logout"]),
        },
    )))
}

/// `POST /{panel}/email-verification/send`: email another verification link.
pub async fn send_verification_link<U: Authenticatable + Serialize + Send + Sync + 'static>(
    panel: CurrentPanel,
    auth: Auth<U>,
    request: Request,
) -> laravel::Result<Redirect> {
    let locale = panel.locale_for(&request);
    let viewer = panel.viewer(&request).await?;
    if is_verified(&panel, &viewer).await? {
        return Ok(Redirect::to(panel.path().to_owned()));
    }
    let user = auth.user().await?.or_abort(401)?;
    let email = viewer.email().or_abort(422)?;
    send_verification(&user, email)?.await?;

    notify(&panel, &locale, "success", "We've sent you a new verification link.")?;
    Ok(Redirect::to(panel.url(&["email-verification", "prompt"])))
}

/// `GET /{panel}/email-verification/verify/{id}/{hash}`, which verification emails link to. The
/// link must be signed, unexpired, and for the signed-in user at their current address.
pub async fn verify_email(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    request
        .validate_signature(&[])
        .map_err(|invalid| laravel::Error::new(403, invalid))?;
    let locale = panel.locale_for(&request);
    let viewer = panel.viewer(&request).await?;
    let id = match &viewer.id {
        Some(Value::String(id)) => id.clone(),
        Some(id) => id.to_string(),
        None => return Err(laravel::abort(401)),
    };
    let hash = email_hash(viewer.email().unwrap_or_default());
    if request.route("id") != Some(id.as_str()) || request.route("hash") != Some(hash.as_str()) {
        return Err(laravel::abort(403));
    }

    if !is_verified(&panel, &viewer).await? {
        let key = viewer.id.as_ref().and_then(record::key_value).or_abort(403)?;
        record::table(panel.user_table())
            .filter(col(panel.user_key()).eq(key))
            .update(Values::new().set("email_verified_at", record::now()))
            .await?;
    }

    notify(&panel, &locale, "success", "Your email address is verified.")?;
    Ok(Redirect::to(panel.path().to_owned()))
}
