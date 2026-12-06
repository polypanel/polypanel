//! The panel's own login, logout, and profile pages, enabled with
//! [`PanelBuilder::login`](crate::panel::PanelBuilder::login).

use laravel::auth::{Auth, Authenticatable};
use laravel::db::{Values, col};
use laravel::hash::Password;
use laravel::http::{Middleware, Next, Response};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Router;
use laravel::validation::{InvalidInput, Rule, Rules};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::accounts;
use crate::panel::{CurrentPanel, Panel};
use crate::record;

/// The session key holding the page a guest asked for before logging in.
const INTENDED: &str = "polypanel.intended";

/// The login routes for one user type: those guests reach, those any signed-in user reaches,
/// and those behind the login (and email verification, when the panel asks for it).
#[derive(Clone, Copy)]
pub(crate) struct Routes {
    pub guest: fn(&mut Router),
    pub registration: fn(&mut Router),
    pub password_reset: fn(&mut Router),
    pub account: fn(&mut Router),
    pub email_verification: fn(&mut Router),
    pub member: fn(&mut Router),
}

pub(crate) fn routes<U: Authenticatable + Serialize + Send + Sync + 'static>() -> Routes {
    Routes {
        guest: guest_routes::<U>,
        registration: accounts::registration_routes::<U>,
        password_reset: accounts::password_reset_routes::<U>,
        account: account_routes::<U>,
        email_verification: accounts::email_verification_routes::<U>,
        member: member_routes::<U>,
    }
}

fn guest_routes<U: Authenticatable + Serialize + Send + Sync + 'static>(route: &mut Router) {
    route.get("/login", show_login);
    route.post("/login", login::<U>);
    route.get("/login/challenge", crate::mfa::show_challenge);
    route.post("/login/challenge", challenge::<U>);
    route.post("/login/challenge/email", crate::mfa::send_challenge_email);
}

fn account_routes<U: Authenticatable + Serialize + Send + Sync + 'static>(route: &mut Router) {
    route.post("/logout", logout::<U>);
}

fn member_routes<U: Authenticatable + Serialize + Send + Sync + 'static>(route: &mut Router) {
    route.get("/profile", show_profile::<U>);
    route.put("/profile", update_profile::<U>);
    route.post("/profile/mfa", crate::mfa::enable);
    route.delete("/profile/mfa", crate::mfa::disable);
    route.post("/profile/mfa/recovery-codes", crate::mfa::regenerate_recovery_codes);
    route.post("/profile/mfa/email/code", crate::mfa::send_profile_email_code);
    route.post("/profile/mfa/email", crate::mfa::enable_email);
    route.delete("/profile/mfa/email", crate::mfa::disable_email);
}

/// The panel props of the pages guests see: branding, language, and the `scope`'s render hooks.
pub(crate) fn guest_panel(panel: &Panel, request: &Request, scope: &str) -> Value {
    json!({
        "brandName": panel.brand_name(),
        "brand": panel.brand(),
        "primaryColor": panel.primary_color(),
        "theme": panel.theme(),
        "language": panel.language(&panel.locale_for(request)),
        "hooks": panel.render_hooks(scope),
    })
}

/// Sends guests to the panel's login page, and answers `401` to JSON requests. Users whose login
/// still waits for a code from their authenticator app go to the challenge, unless
/// `while_challenged` lets them through, as logging out does.
pub(crate) struct PanelAuthenticate {
    pub login_url: String,
    pub while_challenged: bool,
}

impl Middleware for PanelAuthenticate {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if request.authenticated().await? {
            if !self.while_challenged
                && let Some(challenge) = crate::mfa::pending_challenge(&request)
            {
                if request.expects_json() {
                    return Err(laravel::abort(401));
                }
                return Ok(Response::new(Redirect::to(challenge)));
            }
            return Ok(next.run(request).await);
        }
        if request.expects_json() {
            return Err(laravel::abort(401));
        }
        if request.method() == laravel::http::Method::GET
            && let Ok(session) = request.session()
        {
            let path = request.uri().path_and_query().map_or("/", |path| path.as_str());
            session.put(INTENDED, path);
        }
        Ok(Response::new(Redirect::to(self.login_url.clone())))
    }
}

/// `GET /{panel}/login`
pub async fn show_login(panel: CurrentPanel, request: Request) -> laravel::Result<Response> {
    if request.authenticated().await? {
        return Ok(Response::new(Redirect::to(panel.path().to_owned())));
    }
    Ok(Response::new(inertia::render(
        "PolyPanel/Login",
        props! {
            panel => guest_panel(&panel, &request, "login"),
            loginUrl => panel.url(&["login"]),
            registerUrl => panel.has_registration().then(|| panel.url(&["register"])),
            passwordRequestUrl => panel.has_password_reset().then(|| panel.url(&["forgot-password"])),
        },
    )))
}

#[derive(serde::Deserialize)]
struct Credentials {
    #[serde(default)]
    email: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    remember: bool,
}

/// `POST /{panel}/login`
pub async fn login<U: Authenticatable + Serialize + Send + Sync + 'static>(
    panel: CurrentPanel,
    auth: Auth<U>,
    request: Request,
) -> laravel::Result<Redirect> {
    let input: Map<String, Value> = request.parse()?;
    Rules::new()
        .field("email", vec![Rule::required(), Rule::email()])
        .field("password", vec![Rule::required()])
        .validate(&input)
        .await?;
    let credentials: Credentials = serde_json::from_value(Value::Object(input))?;

    let password = Password::from(credentials.password);
    // A user with an authenticator app is remembered only once they give a code.
    let user = auth.attempt(&credentials.email, &password).await?;

    // A user the panel turns away can't log in to it.
    if let Some(user) = auth.user().await?
        && !panel.can_access(&crate::auth::Viewer::of(user))
    {
        auth.logout().await?;
        let mut errors = InvalidInput::new();
        errors.add("email", "These credentials do not match our records.");
        return Err(errors.into());
    }

    let id = serde_json::to_value(user.auth_id())?;
    if crate::mfa::start_challenge(&panel, &request, &id, credentials.remember).await? {
        return Ok(Redirect::to(panel.url(&["login", "challenge"])));
    }
    if credentials.remember {
        auth.login(&user).remember(true).await?;
    }
    Ok(Redirect::to(intended(&panel, &request)))
}

/// Where a user goes once logged in: the panel page they asked for, or the panel.
fn intended(panel: &Panel, request: &Request) -> String {
    request
        .session()
        .ok()
        .and_then(|session| session.pull::<String>(INTENDED))
        .filter(|url| url.starts_with(panel.path()))
        .unwrap_or_else(|| panel.path().to_owned())
}

/// `POST /{panel}/login/challenge`: finish a login with a code from the user's authenticator app,
/// or a recovery code.
pub async fn challenge<U: Authenticatable + Serialize + Send + Sync + 'static>(
    panel: CurrentPanel,
    auth: Auth<U>,
    request: Request,
) -> laravel::Result<Redirect> {
    let Some(remember) = crate::mfa::answer_challenge(&panel, &request).await? else {
        return Ok(Redirect::to(panel.url(&["login"])));
    };
    let user = auth.user().await?.or_abort(401)?;
    // A new session ID, as for any login, and the remember cookie the user asked for.
    auth.login(&user).remember(remember).await?;
    Ok(Redirect::to(intended(&panel, &request)))
}

/// `POST /{panel}/logout`
pub async fn logout<U: Authenticatable + Send + Sync + 'static>(
    panel: CurrentPanel,
    auth: Auth<U>,
) -> laravel::Result<Redirect> {
    auth.logout().await?;
    Ok(Redirect::to(panel.url(&["login"])))
}

/// The logged-in user as JSON, for the profile form.
fn user_json<U: Serialize>(user: &U) -> laravel::Result<Map<String, Value>> {
    match serde_json::to_value(user)? {
        Value::Object(map) => Ok(map),
        _ => Ok(Map::new()),
    }
}

/// `GET /{panel}/profile`
pub async fn show_profile<U: Authenticatable + Serialize + Send + Sync + 'static>(
    panel: CurrentPanel,
    auth: Auth<U>,
    request: Request,
) -> laravel::Result<Page> {
    let user = auth.user().await?.or_abort(401)?;
    let fields = user_json(&user)?;
    let viewer = panel.viewer(&request).await?;
    Ok(inertia::render(
        "PolyPanel/EditProfile",
        props! {
            panel => panel.shell(Some(""), &viewer).await?,
            profile => json!({
                "name": fields.get("name").cloned().unwrap_or(Value::Null),
                "email": fields.get("email").cloned().unwrap_or(Value::Null),
            }),
            profileUrl => panel.url(&["profile"]),
            mfa => crate::mfa::profile_props(
                &panel,
                &request,
                &viewer.id().cloned().unwrap_or(Value::Null),
                fields.get("email").and_then(Value::as_str).unwrap_or_default(),
            )
            .await?,
            emailMfa => crate::mfa::email_profile_props(&panel, &viewer.id().cloned().unwrap_or(Value::Null)).await?,
        },
    ))
}

/// `PUT /{panel}/profile`: change the name and email, and the password when a new one is given
/// with the current one.
pub async fn update_profile<U: Authenticatable + Serialize + Send + Sync + 'static>(
    panel: CurrentPanel,
    auth: Auth<U>,
    request: Request,
) -> laravel::Result<Redirect> {
    let user = auth.user().await?.or_abort(401)?;
    let id = serde_json::to_value(user.auth_id())?;
    let key = record::key_value(&id).or_abort(404)?;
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
                Rule::unique_in::<String>(table.clone(), "email")
                    .ignore(key.clone())
                    .into(),
            ],
        )
        .field("password", vec![Rule::min_length(8)])
        .nullable("password")
        .validate(&input)
        .await?;

    let new_password = input
        .get("password")
        .and_then(Value::as_str)
        .filter(|password| !password.is_empty());
    if let Some(new_password) = new_password {
        let mut invalid = InvalidInput::new();
        let current = input
            .get("current_password")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !auth.check_password(&Password::from(current.to_owned())).await? {
            invalid.add(
                "current_password",
                panel.translate(&locale, "The current password is incorrect.", &[]),
            );
        }
        if input.get("password_confirmation").and_then(Value::as_str) != Some(new_password) {
            invalid.add(
                "password",
                panel.translate(&locale, "The password confirmation does not match.", &[]),
            );
        }
        if !invalid.is_empty() {
            return Err(invalid.into());
        }
    }

    let text = |name: &str| input.get(name).and_then(Value::as_str).unwrap_or_default().to_owned();
    let new_email = text("email");
    let current_email = serde_json::to_value(&user)?
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    // With email change verification, a new address waits for the link sent to it.
    let pending = panel.has_email_change_verification() && !new_email.eq_ignore_ascii_case(&current_email);
    let mut values = Values::new().set("name", text("name"));
    if !pending {
        values = values.set("email", new_email.clone());
    }
    record::table(&table)
        .filter(col(panel.user_key()).eq(key))
        .update(values)
        .await?;
    if let Some(new_password) = new_password {
        auth.update_password(&Password::from(new_password.to_owned())).await?;
    }

    let message = if pending {
        crate::accounts::send_email_change(&user, &current_email, &new_email)?.await?;
        panel.translate(
            &locale,
            "Profile saved. Open the link we sent to :email to start using it.",
            &[("email", &new_email)],
        )
    } else {
        panel.translate(&locale, "Profile saved.", &[])
    };
    inertia::flash("polypanel", json!({ "type": "success", "message": message }))?;
    Ok(Redirect::to(panel.url(&["profile"])))
}
