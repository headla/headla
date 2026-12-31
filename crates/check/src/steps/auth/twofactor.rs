//! Issue #24: two-factor sign-in through the real pages. It is set up with a QR code, asked for
//! at sign-in (a wrong code is refused, a recovery code works) and forced by a role that requires it.
//!
//! Issue #781: turning it on and off on the account page ends the person's other sessions, and the page that made the change
//! stays signed in (also after a reload, which renews with the new refresh cookie).
//!
//! Issue #889: before that reload, a page change loads with the access token the answer brought, with no renewal; and when the
//! renewal fails, the sign-in page shows the recovery codes (`twofactor_kept.rs`).
//!
//! Issue #884: the setup form has no box and the off form says what happens to the other sessions (`twofactor_notes.rs`).

use super::accounts::{api_login, make_user, PASSWORD};
use crate::driver::Admin;
use crate::report::Report;
use crate::steps::mail::mailflows::{remove, signed_out};
use crate::target::{Request, Target};
use headla::libs::services::auth::twofactor::current_code;
use serde_json::json;
use std::time::Duration;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("twofactor", 450)];

/// The button that says the recovery codes are kept, which ends the setup.
pub(super) const CODES_SAVED: &str = "[data-testid=codes-saved]";

/// Set two-factor sign-in up on the account page; the first recovery code.
pub(super) async fn set_up(a: &Admin) -> Result<String, String> {
    let parts = codes_shown(a).await?;
    a.click(CODES_SAVED).await?;
    Ok(parts)
}

/// The setup up to the page with the recovery codes, with [`CODES_SAVED`] not pressed yet; what [`set_up`] gives.
pub(super) async fn codes_shown(a: &Admin) -> Result<String, String> {
    a.click("[data-testid=twofactor-setup]").await?;
    a.wait("[data-testid=twofactor-qr] svg").await?;
    super::twofactor_notes::setup_form(a).await?;
    let secret = a.text("[data-testid=twofactor-secret]").await?;
    let code = current_code(secret.trim())
        .await
        .ok_or("no code for the secret")?;
    a.paste_code("twofactor-code", &code).await?;
    a.click("[data-testid=twofactor-enable]").await?;
    a.wait("[data-testid=recovery-codes]").await?;
    let n = a.count("[data-testid=recovery-code]").await;
    let first = a.text("[data-testid=recovery-code]").await?;
    if n != 10 {
        return Err(format!("{n} recovery codes shown, not 10"));
    }
    Ok(format!("{}|{}|{code}", first.trim(), secret.trim()))
}

/// A code that is valid now and is not `used`: a code works once and for 30 seconds only
/// (ASVS V6.5.5), so after the setup the next one is a step away. Against the in-process server
/// the newest step used is reset instead of waiting for the next one (the once-only rule itself
/// is tested by the server tests); against a URL the next step is awaited.
async fn fresh_code(t: &Target, secret: &str, used: &str) -> Result<String, String> {
    if let Some(local) = t.local() {
        sqlx::query("UPDATE headla_users SET totp_last_step = 0")
            .execute(&local.db.pool)
            .await
            .map_err(|e| e.to_string())?;
    }
    let local = t.local().is_some();
    crate::wait::until("the code to change", Duration::from_secs(35), || async {
        let code = current_code(secret).await?;
        (code != used || local).then_some(code)
    })
    .await
}

/// Enter the password, then (second step) a code.
pub(super) async fn sign_in_with(a: &Admin, email: &str, otp: &str) -> Result<(), String> {
    a.type_into("[data-testid=login-email]", email).await?;
    a.type_into("[data-testid=login-password]", PASSWORD)
        .await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=login-otp-0]").await?;
    a.enter_code("login-otp", otp).await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=app-header]").await
}

/// A new editor `email`, signed in on the admin and on their account page.
async fn new_person_on_account_page(a: &Admin, t: &Target, (admin, email): (&str, &str)) -> Result<(), String> {
    make_user(t, admin, email, &["editor"]).await?;
    signed_out(a).await?;
    a.sign_in(email, PASSWORD).await?;
    a.goto("/admin/account").await
}

/// [`set_up`] in its parts: the first recovery code, the secret and the code the setup used.
async fn set_up_parts(a: &Admin) -> Result<[String; 3], String> {
    let both = set_up(a).await?;
    let mut parts = both.split('|').map(String::from);
    Ok([(); 3].map(|_| parts.next().unwrap_or_default()))
}

async fn code_flow(a: &Admin, t: &Target, admin: &str) -> Result<String, String> {
    let email = "twofa@example.com";
    new_person_on_account_page(a, t, (admin, email)).await?;
    let [recovery, secret, used] = set_up_parts(a).await?;
    let (recovery, secret, used) = (recovery.as_str(), secret.as_str(), used.as_str());
    signed_out(a).await?;
    // A wrong code is refused with its own message; the right one signs in.
    a.type_into("[data-testid=login-email]", email).await?;
    a.type_into("[data-testid=login-password]", PASSWORD)
        .await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=login-otp-0]").await?;
    crate::steps::ui::review_283::code_page(a).await?;
    a.enter_code("login-otp", "000000").await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=login-error]").await?;
    let said = a.text("[data-testid=login-error]").await?;
    if !said.contains("not right") {
        return Err(format!("a wrong code answered \"{said}\""));
    }
    let next = fresh_code(t, secret, used).await?;
    a.enter_code("login-otp", &next).await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=app-header]").await?;
    // A recovery code signs in too.
    signed_out(a).await?;
    sign_in_with(a, email, recovery).await?;
    remove(t, admin, email).await;
    Ok("two-factor sign-in was set up on the account page (QR code, key, 10 recovery codes shown once); sign-in then asked for a code, refused a wrong one and took the right one, and a recovery code signed in too".into())
}

/// The account page after a full load (a renewal with the refresh cookie) still signed in: the sessions card is there and the
/// sign-in page is not.
async fn still_signed_in(a: &Admin, after: &str) -> Result<(), String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=sessions-card]")
        .await
        .map_err(|e| format!("after {after}, the account page did not open signed in: {e}"))?;
    match a.count("[data-testid=login-card]").await {
        0 => Ok(()),
        n => Err(format!("after {after}, {n} sign-in card(s) are shown")),
    }
}

/// Issue #889: the admin keeps the new access token of the answer (design point 3 of #781). Every renewal with the refresh cookie
/// is held from before the setup until a page change in the app has made an authenticated call, so that call passes only with
/// the kept token. `still_signed_in` cannot show this: its full load renews with the cookie the answer set. The parts of
/// [`set_up`].
async fn on_with_kept_token(a: &Admin) -> Result<[String; 3], String> {
    // The account page is up, so its own renewal of the full load is done before the hold.
    a.wait("[data-testid=twofactor-setup]").await?;
    let held = a.hold("/auth/refresh").await?;
    let parts = set_up_parts(a).await;
    let listed = match parts {
        Ok(_) => match a.click("[data-testid=nav-articles]").await {
            Ok(()) => a.wait("[data-testid=item-row]").await,
            Err(e) => Err(e),
        },
        Err(_) => Ok(()),
    };
    let renewals = a.let_go(held).await;
    let parts = parts?;
    listed.map_err(|e| format!("after turning two-factor sign-in on, the articles did not load with the kept token: {e}"))?;
    match renewals {
        0 => Ok(parts),
        n => Err(format!("after turning two-factor sign-in on, the admin renewed with the refresh cookie {n} time(s) instead of using the kept token")),
    }
}

/// Whether the API session `access` ended (its access token is refused).
async fn ended(t: &Target, access: &str) -> bool {
    let me = t.call(Request::new("GET", "/users/me").token(Some(access))).await;
    me.status == 401
}

/// Issue #781: turning it on, then off, on the account page ends a session the person made elsewhere each time, and this page
/// stays signed in.
async fn own_change_flow(a: &Admin, t: &Target, admin: &str) -> Result<String, String> {
    let email = "twofa-own@example.com";
    new_person_on_account_page(a, t, (admin, email)).await?;
    let (elsewhere, _) = api_login(t, email, PASSWORD).await?;
    let [_, secret, used] = on_with_kept_token(a).await?;
    let (secret, used) = (secret.as_str(), used.as_str());
    if !ended(t, &elsewhere).await {
        return Err("turning two-factor sign-in on left the person's other session signed in".into());
    }
    still_signed_in(a, "turning two-factor sign-in on").await?;
    // A session made while it is on, with a code, ends when it is turned off.
    let code = fresh_code(t, secret, used).await?;
    let body = json!({"email": email, "password": PASSWORD, "otp": code});
    let signed = t.call(Request::new("POST", "/auth/login").body(body)).await;
    let elsewhere = signed.data()["access_token"].as_str().unwrap_or("").to_string();
    if elsewhere.is_empty() {
        return Err(format!("no API sign-in with a code: {} {}", signed.status, signed.text));
    }
    super::twofactor_notes::off_form(a).await?;
    a.type_into("[data-testid=tf-password]", PASSWORD).await?;
    a.paste_code("tf-code", &fresh_code(t, secret, &code).await?).await?;
    a.click("[data-testid=tf-disable]").await?;
    a.wait_toast("Two-factor sign-in is off").await?;
    if !ended(t, &elsewhere).await {
        return Err("turning two-factor sign-in off left the person's other session signed in".into());
    }
    still_signed_in(a, "turning two-factor sign-in off").await?;
    a.wait("[data-testid=twofactor-setup]").await?;
    remove(t, admin, email).await;
    Ok("turning two-factor sign-in on and then off on the account page each ended the person's session elsewhere, and the page stayed signed in, also after a reload; before the reload, the articles loaded with the kept token and no renewal".into())
}

/// Issue #889: the recovery codes reach the sign-in page when the session ended (`twofactor_kept.rs`).
async fn kept_codes_flow(a: &Admin, t: &Target, admin: &str) -> Result<String, String> {
    let email = "twofa-kept@example.com";
    new_person_on_account_page(a, t, (admin, email)).await?;
    let done = super::twofactor_kept::kept_flow(a, email).await;
    remove(t, admin, email).await;
    done
}

/// A role that requires it: the person lands on the account page until it is set up.
async fn required_flow(a: &Admin, t: &Target, admin: &str) -> Result<String, String> {
    let made = t
        .call(
            Request::new("POST", "/roles")
                .token(Some(admin))
                .body(json!({"name": "Needs two-factor"})),
        )
        .await;
    let role = made.data()["id"]
        .as_str()
        .ok_or("no role made")?
        .to_string();
    let on = json!({"require_two_factor": true});
    t.call(
        Request::new("PATCH", &format!("/roles/{role}"))
            .token(Some(admin))
            .body(on),
    )
    .await;
    let email = "needs2fa@example.com";
    make_user(t, admin, email, &[&role]).await?;
    signed_out(a).await?;
    a.type_into("[data-testid=login-email]", email).await?;
    a.type_into("[data-testid=login-password]", PASSWORD)
        .await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=two-factor-required]").await?;
    // The page draws the banner first and the setup card when its data has come: look when it has.
    a.wait("[data-testid=twofactor-setup]").await?;
    let (sessions, setup) = (
        a.count("[data-testid=sessions-card]").await,
        a.count("[data-testid=twofactor-setup]").await,
    );
    if sessions != 0 || setup != 1 {
        return Err(format!(
            "limited page: {sessions} sessions card(s), {setup} setup button(s)"
        ));
    }
    set_up(a).await?;
    // The limit is lifted: the account page now has its sessions again.
    a.goto("/admin/account").await?;
    a.wait("[data-testid=sessions-card]").await?;
    let banner = a.count("[data-testid=two-factor-required]").await;
    remove(t, admin, email).await;
    t.call(Request::new("DELETE", &format!("/roles/{role}")).token(Some(admin)))
        .await;
    if banner != 0 {
        return Err("the banner is still shown after the setup".into());
    }
    Ok("a role that requires two-factor sign-in put the person on their account page with only the setup; after the setup the rest of the account page and the admin opened".into())
}

pub(crate) async fn two_factor(a: &Admin, t: &Target, r: &mut Report) {
    let checked = async {
        let admin = t.admin().await;
        let admin = admin.ok_or("no admin token")?;
        // Each flow runs only when the one before passed; the administrator signs in again either way.
        let flows = async {
            let first = code_flow(a, t, &admin).await?;
            let second = required_flow(a, t, &admin).await?;
            let third = own_change_flow(a, t, &admin).await?;
            let fourth = kept_codes_flow(a, t, &admin).await?;
            Ok::<String, String>(format!("{first} {second} {third} {fourth}"))
        }
        .await;
        signed_out(a).await?;
        a.sign_in("admin@example.com", crate::password::demo())
            .await?;
        flows
    }
    .await;
    match checked {
        Ok(d) => r.record("twofactor", true, d),
        Err(e) => r.record("twofactor", false, format!("{e} (at {})", a.path().await)),
    }
}
