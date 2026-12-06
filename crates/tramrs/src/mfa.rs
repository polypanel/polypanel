//! Multi-factor authentication with an authenticator app (TOTP, RFC 6238) and recovery codes,
//! enabled with
//! [`PanelBuilder::multi_factor_authentication`](crate::PanelBuilder::multi_factor_authentication).
//!
//! A user sets the app up on their profile page: Tram shows a QR code for a new secret, and saves
//! it once the user types a code from the app. The user then gets eight recovery codes, each good
//! for one login without the app. From then on, logging in asks for a code after the password.
//!
//! The secret and the recovery codes' hashes are stored encrypted with the application key, in
//! two columns of the users table that `tram:mfa-table` adds.

use hmac::{Hmac, KeyInit, Mac};
use laravel::db::{Value as DbValue, Values, col};
use laravel::http::{Middleware, Next, Response};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::ToSpan;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::Digest;

use crate::panel::{CurrentPanel, Panel};
use crate::record::{self, Record};

/// The users table's column that holds the encrypted secret.
pub const SECRET_COLUMN: &str = "app_authentication_secret";
/// The users table's column that holds the encrypted hashes of the unused recovery codes.
pub const RECOVERY_CODES_COLUMN: &str = "app_authentication_recovery_codes";

/// The session key holding the secret being set up, encrypted.
const SETUP: &str = "tram.mfa.setup";
/// The session key that marks a login waiting for its code.
const CHALLENGE: &str = "tram.mfa.challenge";
/// The session key holding new recovery codes, shown once.
const NEW_CODES: &str = "tram.mfa.codes";

/// Seconds each code lasts.
const STEP: u64 = 30;
/// How many recovery codes a user gets.
const RECOVERY_CODES: usize = 8;

/// A login waiting for its code: where to answer it, and whether to remember the user after.
#[derive(Serialize, Deserialize)]
struct Challenge {
    url: String,
    remember: bool,
}

// ---------------------------------------------------------------------------------------------
// TOTP

/// A new random secret, in base32 as authenticator apps take it.
pub fn generate_secret() -> String {
    let mut bytes = [0u8; 20];
    getrandom::fill(&mut bytes).expect("the operating system's random number generator failed");
    base32_encode(&bytes)
}

/// The code an authenticator app with `secret` shows now: handy in tests.
pub fn current_code(secret: &str) -> String {
    code_at(secret, unix_now()).unwrap_or_default()
}

/// The 6-digit code for `secret` at `unix_time`.
pub fn code_at(secret: &str, unix_time: u64) -> Option<String> {
    Some(code_for_step(&base32_decode(secret)?, unix_time / STEP))
}

/// The time step whose code is `code`, among the current one and those either side of it, to
/// allow for clocks a little apart.
fn matching_step(secret: &str, code: &str, unix_time: u64) -> Option<u64> {
    let key = base32_decode(secret)?;
    let code = code.trim().replace([' ', '-'], "");
    if code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let now = unix_time / STEP;
    [now, now.saturating_sub(1), now + 1]
        .into_iter()
        .find(|step| constant_time_eq(code_for_step(&key, *step).as_bytes(), code.as_bytes()))
}

fn code_for_step(key: &[u8], step: u64) -> String {
    let mut mac = Hmac::<sha1::Sha1>::new_from_slice(key).expect("HMAC takes keys of any length");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[hash.len() - 1] & 0x0f);
    let binary = u32::from_be_bytes([hash[offset], hash[offset + 1], hash[offset + 2], hash[offset + 3]]) & 0x7fff_ffff;
    format!("{:06}", binary % 1_000_000)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len() && left.iter().zip(right).fold(0u8, |diff, (a, b)| diff | (a ^ b)) == 0
}

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            out.push(char::from(ALPHABET[((buffer >> (bits - 5)) & 31) as usize]));
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(char::from(ALPHABET[((buffer << (5 - bits)) & 31) as usize]));
    }
    out
}

fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for char in text.chars().filter(|char| !matches!(char, ' ' | '=')) {
        let value = ALPHABET
            .iter()
            .position(|letter| char::from(*letter) == char.to_ascii_uppercase())?;
        buffer = (buffer << 5) | value as u32;
        bits += 5;
        if bits >= 8 {
            out.push((buffer >> (bits - 8)) as u8);
            bits -= 8;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The `otpauth://` URL an authenticator app reads from the QR code.
pub fn provisioning_uri(issuer: &str, account: &str, secret: &str) -> String {
    let encode = |text: &str| {
        text.bytes()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
                _ => format!("%{byte:02X}"),
            })
            .collect::<String>()
    };
    format!(
        "otpauth://totp/{}:{}?secret={secret}&issuer={}&algorithm=SHA1&digits=6&period={STEP}",
        encode(issuer),
        encode(account),
        encode(issuer),
    )
}

/// `text` as a QR code, in SVG.
fn qr_code(text: &str) -> String {
    match qrcode::QrCode::new(text.as_bytes()) {
        Ok(code) => code
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(192, 192)
            .quiet_zone(true)
            .build(),
        Err(_) => String::new(),
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

// ---------------------------------------------------------------------------------------------
// Recovery codes

/// Eight new recovery codes, as `a1b2c-d3e4f`.
fn new_recovery_codes() -> Vec<String> {
    (0..RECOVERY_CODES)
        .map(|_| {
            let code = laravel::str::random(10).to_lowercase();
            format!("{}-{}", &code[..5], &code[5..])
        })
        .collect()
}

fn hash_recovery_code(code: &str) -> String {
    let normalized = code.trim().to_lowercase().replace([' ', '-'], "");
    let digest = sha2::Sha256::digest(normalized.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

// ---------------------------------------------------------------------------------------------
// Storage

fn user_key(user: &Value) -> laravel::Result<DbValue<'static>> {
    record::key_value(user).or_abort(401)
}

async fn user_row(panel: &Panel, user: &Value) -> laravel::Result<Map<String, Value>> {
    let row = laravel::db::table(panel.user_table().to_owned())
        .filter(col(panel.user_key()).eq(user_key(user)?))
        .first::<Record>()
        .await?
        .or_abort(401)?;
    Ok(row.0)
}

fn decrypted(row: &Map<String, Value>, column: &str) -> Option<String> {
    row.get(column)
        .and_then(Value::as_str)
        .filter(|payload| !payload.is_empty())
        .and_then(|payload| laravel::crypt::decrypt_string(payload).ok())
}

/// The user's secret, when they have set up an authenticator app.
async fn secret_of(panel: &Panel, user: &Value) -> laravel::Result<Option<String>> {
    Ok(decrypted(&user_row(panel, user).await?, SECRET_COLUMN))
}

/// Whether the user has set up an authenticator app.
pub async fn enabled(panel: &Panel, user: &Value) -> laravel::Result<bool> {
    Ok(secret_of(panel, user).await?.is_some())
}

async fn save(panel: &Panel, user: &Value, secret: Option<&str>, codes: Option<&[String]>) -> laravel::Result<()> {
    let encrypt = |text: Option<String>| -> laravel::Result<Option<String>> {
        text.map(|text| laravel::crypt::encrypt_string(&text)).transpose()
    };
    let hashes = codes.map(|codes| {
        serde_json::to_string(&codes.iter().map(|code| hash_recovery_code(code)).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    laravel::db::table(panel.user_table().to_owned())
        .filter(col(panel.user_key()).eq(user_key(user)?))
        .update(
            Values::new()
                .set(SECRET_COLUMN, encrypt(secret.map(str::to_owned))?)
                .set(RECOVERY_CODES_COLUMN, encrypt(hashes)?),
        )
        .await?;
    Ok(())
}

/// Whether `code` is the user's current code from their app, or one of their unused recovery
/// codes, which it then uses up. A code from the app works once.
async fn check(panel: &Panel, user: &Value, code: &str) -> laravel::Result<bool> {
    let row = user_row(panel, user).await?;
    let Some(secret) = decrypted(&row, SECRET_COLUMN) else {
        return Ok(false);
    };
    if let Some(step) = matching_step(&secret, code, unix_now()) {
        let key = format!("tram.mfa.used.{}.{step}", user.to_string().trim_matches('"'));
        return laravel::cache::add(&key, true, 2.minutes()).await;
    }

    let mut hashes: Vec<String> = decrypted(&row, RECOVERY_CODES_COLUMN)
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default();
    let hash = hash_recovery_code(code);
    let Some(index) = hashes
        .iter()
        .position(|stored| constant_time_eq(stored.as_bytes(), hash.as_bytes()))
    else {
        return Ok(false);
    };
    hashes.remove(index);
    let json = serde_json::to_string(&hashes)?;
    laravel::db::table(panel.user_table().to_owned())
        .filter(col(panel.user_key()).eq(user_key(user)?))
        .update(Values::new().set(RECOVERY_CODES_COLUMN, laravel::crypt::encrypt_string(&json)?))
        .await?;
    Ok(true)
}

/// How many unused recovery codes the user has.
fn recovery_codes_left(row: &Map<String, Value>) -> usize {
    decrypted(row, RECOVERY_CODES_COLUMN)
        .and_then(|json| serde_json::from_str::<Vec<String>>(&json).ok())
        .map_or(0, |hashes| hashes.len())
}

/// Checks `code` with a limit of five tries a minute for the user, and fails with an error on
/// `field` when it is wrong.
async fn require_code(panel: &Panel, locale: &str, user: &Value, code: &str, field: &str) -> laravel::Result<()> {
    let key = format!("tram.mfa.{}", user.to_string().trim_matches('"'));
    if rate_limit::attempt(&key, Limit::per(5, 1.minutes())).await?.is_err() {
        let mut errors = InvalidInput::new();
        errors.add(
            field,
            panel.translate(locale, "Too many attempts. Try again in a minute.", &[]),
        );
        return Err(errors.into());
    }
    if !check(panel, user, code).await? {
        let mut errors = InvalidInput::new();
        errors.add(field, panel.translate(locale, "The code is invalid.", &[]));
        return Err(errors.into());
    }
    rate_limit::clear(&key).await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Login

/// Whether the logged-in `user` must give a code before using the panel, and if so, marks the
/// session so every panel sends them to the challenge until they do.
pub(crate) async fn start_challenge(
    panel: &Panel,
    request: &Request,
    user: &Value,
    remember: bool,
) -> laravel::Result<bool> {
    if !panel.has_multi_factor_authentication() || !enabled(panel, user).await? {
        return Ok(false);
    }
    let session = request.session()?;
    session.put(
        CHALLENGE,
        Challenge {
            url: panel.url(&["login", "challenge"]),
            remember,
        },
    );
    Ok(true)
}

/// Where the request's user must give their code, when their login is waiting for one.
pub(crate) fn pending_challenge(request: &Request) -> Option<String> {
    let challenge: Challenge = request.session().ok()?.get(CHALLENGE)?;
    Some(challenge.url)
}

/// Whether the request's user still owes a code from their authenticator app: use it to guard
/// your own routes the way Tram guards the panel's.
pub fn awaiting_code(request: &Request) -> bool {
    pending_challenge(request).is_some()
}

/// `GET /{panel}/login/challenge`
pub async fn show_challenge(panel: CurrentPanel, request: Request) -> laravel::Result<Response> {
    if pending_challenge(&request).is_none() {
        return Ok(Response::new(Redirect::to(panel.url(&["login"]))));
    }
    Ok(Response::new(inertia::render(
        "Tram/MfaChallenge",
        props! {
            panel => crate::login::guest_panel(&panel, &request, "login"),
            challengeUrl => panel.url(&["login", "challenge"]),
            logoutUrl => panel.url(&["logout"]),
        },
    )))
}

/// The answer to the challenge: whether to remember the user, when the code is right.
pub(crate) async fn answer_challenge(panel: &Panel, request: &Request) -> laravel::Result<Option<bool>> {
    let session = request.session()?;
    let Some(challenge) = session.get::<Challenge>(CHALLENGE) else {
        return Ok(None);
    };
    let viewer = panel.viewer(request).await?;
    let user = viewer.id().cloned().or_abort(401)?;
    let input: Map<String, Value> = request.parse()?;
    let code = input.get("code").and_then(Value::as_str).unwrap_or_default();
    require_code(panel, &panel.locale_for(request), &user, code, "code").await?;
    session.forget(CHALLENGE);
    Ok(Some(challenge.remember))
}

/// Sends users whose login waits for a code to the challenge, and, in a panel that requires an
/// authenticator app, users without one to their profile.
pub(crate) struct RequireAppAuthentication {
    pub panel: Panel,
}

impl Middleware for RequireAppAuthentication {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let profile = self.panel.url(&["profile"]);
        if self.panel.requires_multi_factor_authentication() && !request.path().starts_with(&profile) {
            let viewer = self.panel.viewer(&request).await?;
            if let Some(user) = viewer.id()
                && !enabled(&self.panel, user).await?
            {
                if request.expects_json() {
                    return Err(laravel::abort(403));
                }
                let locale = self.panel.locale_for(&request);
                inertia::flash(
                    "tram",
                    json!({
                        "type": "warning",
                        "message": self.panel.translate(&locale, "Set up an authenticator app to continue.", &[]),
                    }),
                )?;
                return Ok(Response::new(Redirect::to(profile)));
            }
        }
        Ok(next.run(request).await)
    }
}

// ---------------------------------------------------------------------------------------------
// Profile

/// The profile page's `mfa` prop: whether the user has an app, the secret to set one up with,
/// and new recovery codes to show once.
pub(crate) async fn profile_props(
    panel: &Panel,
    request: &Request,
    user: &Value,
    email: &str,
) -> laravel::Result<Value> {
    if !panel.has_multi_factor_authentication() {
        return Ok(Value::Null);
    }
    let row = user_row(panel, user).await?;
    let enabled = decrypted(&row, SECRET_COLUMN).is_some();
    let session = request.session()?;
    let setup = if enabled {
        session.forget(SETUP);
        Value::Null
    } else {
        let secret = match session
            .get::<String>(SETUP)
            .and_then(|payload| laravel::crypt::decrypt_string(&payload).ok())
        {
            Some(secret) => secret,
            None => {
                let secret = generate_secret();
                session.put(SETUP, laravel::crypt::encrypt_string(&secret)?);
                secret
            }
        };
        let uri = provisioning_uri(panel.brand_name(), email, &secret);
        json!({ "secret": secret, "uri": uri, "qrCode": qr_code(&uri) })
    };
    Ok(json!({
        "enabled": enabled,
        "required": panel.requires_multi_factor_authentication(),
        "setup": setup,
        "recoveryCodes": session.pull::<Vec<String>>(NEW_CODES),
        "recoveryCodesLeft": recovery_codes_left(&row),
        "url": panel.url(&["profile", "mfa"]),
        "recoveryCodesUrl": panel.url(&["profile", "mfa", "recovery-codes"]),
    }))
}

fn code_input(request: &Request) -> laravel::Result<String> {
    let input: Map<String, Value> = request.parse()?;
    Ok(input.get("code").and_then(Value::as_str).unwrap_or_default().to_owned())
}

fn saved(panel: &Panel, request: &Request, message: &str) -> laravel::Result<Redirect> {
    let locale = panel.locale_for(request);
    inertia::flash(
        "tram",
        json!({ "type": "success", "message": panel.translate(&locale, message, &[]) }),
    )?;
    Ok(Redirect::to(panel.url(&["profile"])))
}

/// `POST /{panel}/profile/mfa`: save the secret being set up, once `code` shows the app has it.
pub async fn enable(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    panel.has_multi_factor_authentication().then_some(()).or_abort(404)?;
    let viewer = panel.viewer(&request).await?;
    let user = viewer.id().cloned().or_abort(401)?;
    let locale = panel.locale_for(&request);
    let session = request.session()?;
    let secret = session
        .get::<String>(SETUP)
        .and_then(|payload| laravel::crypt::decrypt_string(&payload).ok())
        .or_abort(409)?;
    let code = code_input(&request)?;
    if matching_step(&secret, &code, unix_now()).is_none() {
        let mut errors = InvalidInput::new();
        errors.add("code", panel.translate(&locale, "The code is invalid.", &[]));
        return Err(errors.into());
    }
    let codes = new_recovery_codes();
    save(&panel, &user, Some(&secret), Some(&codes)).await?;
    session.forget(SETUP);
    session.put(NEW_CODES, &codes);
    saved(&panel, &request, "Authenticator app enabled.")
}

/// `DELETE /{panel}/profile/mfa`: forget the user's app, given a code from it or a recovery code.
pub async fn disable(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    panel.has_multi_factor_authentication().then_some(()).or_abort(404)?;
    // A panel that requires an app doesn't let users turn theirs off.
    (!panel.requires_multi_factor_authentication())
        .then_some(())
        .or_abort(403)?;
    let viewer = panel.viewer(&request).await?;
    let user = viewer.id().cloned().or_abort(401)?;
    let code = code_input(&request)?;
    require_code(&panel, &panel.locale_for(&request), &user, &code, "disable_code").await?;
    save(&panel, &user, None, None).await?;
    saved(&panel, &request, "Authenticator app disabled.")
}

/// `POST /{panel}/profile/mfa/recovery-codes`: replace the user's recovery codes, given a code.
pub async fn regenerate_recovery_codes(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    panel.has_multi_factor_authentication().then_some(()).or_abort(404)?;
    let viewer = panel.viewer(&request).await?;
    let user = viewer.id().cloned().or_abort(401)?;
    let code = code_input(&request)?;
    require_code(&panel, &panel.locale_for(&request), &user, &code, "recovery_code").await?;
    let secret = secret_of(&panel, &user).await?.or_abort(409)?;
    let codes = new_recovery_codes();
    save(&panel, &user, Some(&secret), Some(&codes)).await?;
    request.session()?.put(NEW_CODES, &codes);
    saved(&panel, &request, "New recovery codes generated.")
}

/// The migration `tram:mfa-table` writes.
pub(crate) const MIGRATION: &str = r#"use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.text("app_authentication_secret").nullable();
            table.text("app_authentication_recovery_codes").nullable();
        })
        .await
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_match_rfc_6238() {
        // RFC 6238's SHA-1 key, "12345678901234567890", in base32.
        let secret = base32_encode(b"12345678901234567890");
        assert_eq!(secret, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(base32_decode(&secret).unwrap(), b"12345678901234567890");
        assert_eq!(code_at(&secret, 59).unwrap(), "287082");
        assert_eq!(code_at(&secret, 1_111_111_109).unwrap(), "081804");
        assert_eq!(code_at(&secret, 2_000_000_000).unwrap(), "279037");
    }

    #[test]
    fn codes_from_the_neighbouring_steps_match() {
        let secret = generate_secret();
        assert_eq!(secret.len(), 32);
        let now = 1_800_000_000;
        let code = code_at(&secret, now - 30).unwrap();
        assert_eq!(matching_step(&secret, &code, now), Some(now / STEP - 1));
        assert_eq!(
            matching_step(&secret, &format!("{} {}", &code[..3], &code[3..]), now),
            Some(now / STEP - 1)
        );
        assert_eq!(matching_step(&secret, &code, now + 90), None);
        assert_eq!(matching_step(&secret, "12345", now), None);
    }

    #[test]
    fn recovery_codes_hash_without_case_or_dashes() {
        let codes = new_recovery_codes();
        assert_eq!(codes.len(), 8);
        assert_eq!(codes[0].len(), 11);
        assert_eq!(hash_recovery_code("ABCDE-12345"), hash_recovery_code("abcde12345"));
    }
}
