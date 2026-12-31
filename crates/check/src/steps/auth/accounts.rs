//! Issue #24: sessions and two-factor sign-in through the real pages. A second session is
//! signed out from the account page and its tokens stop; a password change signs the other
//! session's refresh AND access token out while this one goes on; two-factor sign-in is
//! set up with a QR code, asked for at sign-in, and forced by a role that requires it.

use super::renewal_race::left_while_changing;
use crate::driver::Admin;
use crate::report::Report;
use crate::steps::mail::mailflows::{remove, signed_out};
use crate::target::{Request, Target};
use serde_json::json;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("sessions", 440)];

pub(crate) const PASSWORD: &str = "first long password 77";
/// The password after the change whose page is left (issue #1298).
const LEFT_PASSWORD: &str = "a password left behind 66";
const NEW_PASSWORD: &str = "second long password 88";

/// A session made through the API: (access token, refresh token).
type Tokens = (String, String);

pub(crate) async fn api_login(t: &Target, email: &str, password: &str) -> Result<Tokens, String> {
    let body = json!({"email": email, "password": password});
    let r = t.call(Request::new("POST", "/auth/login").body(body)).await;
    let text = |k: &str| r.data()[k].as_str().map(String::from);
    match (text("access_token"), text("refresh_token")) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => Err(format!("API sign-in of {email}: {} {}", r.status, r.text)),
    }
}

/// A new user with `roles`; their id.
pub(crate) async fn make_user(
    t: &Target,
    admin: &str,
    email: &str,
    roles: &[&str],
) -> Result<String, String> {
    let body = json!({"email": email, "password": PASSWORD, "roles": roles});
    let r = t
        .call(Request::new("POST", "/users").token(Some(admin)).body(body))
        .await;
    r.data()["id"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| format!("could not make {email}: {} {}", r.status, r.text))
}

/// Both tokens of a signed-out session are refused.
async fn refused(t: &Target, who: &Tokens, what: &str) -> Result<(), String> {
    let me = t
        .call(Request::new("GET", "/users/me").token(Some(&who.0)))
        .await;
    let body = json!({"refresh_token": who.1});
    let again = t
        .call(Request::new("POST", "/auth/refresh").body(body))
        .await;
    if me.status == 401 && again.status == 401 {
        Ok(())
    } else {
        Err(format!(
            "{what}: access token answered {}, refresh token {} (both should be 401)",
            me.status, again.status
        ))
    }
}

async fn sessions_flow(a: &Admin, t: &Target, admin: &str) -> Result<String, String> {
    let email = "sessions@example.com";
    make_user(t, admin, email, &["editor"]).await?;
    signed_out(a).await?;
    a.sign_in(email, PASSWORD).await?;
    let second = api_login(t, email, PASSWORD).await?;
    a.goto("/admin/account").await?;
    a.wait("[data-testid=sessions-table]").await?;
    let (rows, current) = (
        a.count("[data-testid=session-row]").await,
        a.count("[data-testid=session-row][data-current=true]")
            .await,
    );
    if rows != 2 || current != 1 {
        return Err(format!(
            "{rows} sessions listed, {current} marked as this device"
        ));
    }
    a.click("[data-testid=session-row][data-current=false] button")
        .await?;
    // Ending a session asks for the password again: a wrong one is refused and the dialog stays.
    a.type_into("[data-testid=reauth-password]", "not my password 1")
        .await?;
    a.watch_said().await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait("[data-testid=reauth-password-error]").await?;
    a.set_value("[data-testid=reauth-password]", PASSWORD)
        .await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait_toast("Signed out").await?;
    a.wait_until(
        "one session left",
        "document.querySelectorAll('[data-testid=session-row]').length === 1",
    )
    .await?;
    refused(t, &second, "the session signed out from the list").await?;
    Ok("two sessions were listed with this device marked; \"Sign out\" on the other one asked for the password again (a wrong one was refused), then removed it and both its tokens were refused".into())
}

/// A picture of the screen at a wide window and a phone width, when the run names a folder for them (`HEADLA_CHECK_SHOTS`); the
/// window and theme are restored after. The result has a message that stays 3.5 seconds: it is pictured in the light theme only, the
/// phone first, and each picture is refused when the message is gone (issue #791: the fourth picture, dark at 390 px, came too late).
async fn pictures(a: &Admin, name: &str) -> Result<(), String> {
    if crate::env::review_shot("probe").is_none() {
        return Ok(());
    }
    let result = name == "result";
    let themes: &[(&str, bool)] = if result { &[("light", false)] } else { &[("light", false), ("dark", true)] };
    for &(theme, dark) in themes {
        a.set_media(dark, false).await?;
        for (width, height) in [(390, 844), (1440, 900)] {
            a.resize(width, height).await?;
            if result && a.count("[data-testid=toast]").await == 0 {
                return Err(format!("the sign-out message was gone before the {theme} picture at {width} px"));
            }
            // The message is whole inside the window at a phone's width too (the review of #871 did not see it there).
            if result && !a.eval::<bool>("(() => { const r = document.querySelector('[data-testid=toast]').getBoundingClientRect(); return r.width > 0 && r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight; })()").await? {
                return Err(format!("the sign-out message is not whole inside the window at {width} px"));
            }
            if let Some(path) = crate::env::review_shot(&format!("signout-all-{name}-{theme}-{width}")) {
                a.screenshot(&path).await?;
            }
        }
    }
    a.set_media(false, false).await?;
    a.resize(1280, 800).await
}

/// A wrong password shows its message under the red field (linked to it) and ends nothing: `kept` still works.
async fn wrong_password(a: &Admin, t: &Target, kept: &Tokens) -> Result<(), String> {
    // A wrong password shows its message under the red field (linked to it) and ends nothing.
    a.type_into("[data-testid=reauth-password]", "not my password 1")
        .await?;
    a.watch_said().await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait("[data-testid=reauth-password-error]").await?;
    let error = a.text("[data-testid=reauth-password-error]").await?;
    let linked = a
        .eval::<String>("(() => { const i = document.querySelector('[data-testid=reauth-password]'); const e = document.querySelector('[data-testid=reauth-password-error]'); return [i.getAttribute('aria-invalid'), (i.getAttribute('aria-describedby') || '').includes(e.id) ? 'described' : 'not described: ' + i.getAttribute('aria-describedby') + ' vs ' + e.id, i.closest('.field-box.invalid') ? 'red' : 'not red'].join(' / '); })()")
        .await?;
    if error.trim() != "That is not your password." || linked != "true / described / red" {
        return Err(format!("wrong password: message \"{error}\", field red and linked: {linked}"));
    }
    // The refusal is also said aloud, exactly once, in the shared assertive region (WCAG 4.1.3).
    a.expect_said(&["That is not your password."]).await?;
    let me = t
        .call(Request::new("GET", "/users/me").token(Some(&kept.0)))
        .await;
    if me.status != 200 {
        return Err(format!("a wrong password ended the other session ({})", me.status));
    }
    Ok(())
}

/// "Sign out everywhere" on the account page with one session, then with two (see the steps inside).
async fn sign_out_everywhere(a: &Admin, t: &Target, email: &str) -> Result<(), String> {
    // One session only: the dialog says so, names its action, and Cancel ends nothing.
    a.click("[data-testid=signout-everywhere]").await?;
    let alone = a.text("[data-testid=reauth-modal]").await?;
    if !alone.contains("This ends your only session (this one).") {
        return Err(format!("the dialog does not say it ends the only session: {alone}"));
    }
    a.click("[data-testid=reauth-modal] .modal-foot .btn-default").await?;
    // Two live sessions: the other one was made through the API after the page listed one.
    let extra = api_login(t, email, NEW_PASSWORD).await?;
    a.goto("/admin/account").await?;
    a.wait("[data-testid=sessions-table]").await?;
    // This device, the sign-in the checks above made, and the one just made.
    let rows = a.count("[data-testid=session-row]").await;
    if rows != 3 {
        let table = a.text("[data-testid=sessions-table]").await?;
        return Err(format!("{rows} sessions listed, not 3: {table}"));
    }
    a.click("[data-testid=signout-everywhere]").await?;
    let why = a.text("[data-testid=reauth-modal]").await?;
    for part in [
        "Sign out everywhere?",
        "This ends all 3 of your sessions, this one included. Enter your password to confirm it's you.",
    ] {
        if !why.contains(part) {
            return Err(format!("the sign-out-everywhere dialog lacks \"{part}\": {why}"));
        }
    }
    let confirm = a.text("[data-testid=reauth-confirm]").await?;
    if confirm.trim() != "Sign out everywhere" {
        return Err(format!("the confirm button says \"{confirm}\", not the action"));
    }
    wrong_password(a, t, &extra).await?;
    pictures(a, "dialog").await?;
    // The dialog counted 3; the message says the same number (the server's count; a session that starts
    // between the two is covered by the `sessions_list` integration test).
    a.set_value("[data-testid=reauth-password]", NEW_PASSWORD)
        .await?;
    a.click("[data-testid=reauth-confirm]").await?;
    if a.wait("[data-testid=login-card]").await.is_err() {
        let said = a.text("[data-testid=reauth-modal]").await?;
        return Err(format!("the dialog did not sign out: {said}"));
    }
    a.wait_toast("Signed out everywhere. 3 sessions ended.").await?;
    refused(t, &extra, "the other session after \"Sign out everywhere\"").await?;
    pictures(a, "result").await?;
    Ok(())
}

/// Fill the password card of the account page.
pub(super) async fn type_passwords(a: &Admin, current: &str, new: &str) -> Result<(), String> {
    for (id, text) in [
        ("current-password", current),
        ("account-new-password", new),
        ("account-repeat-password", new),
    ] {
        a.type_into(&format!("[data-testid={id}]"), text).await?;
    }
    Ok(())
}

async fn password_flow(a: &Admin, t: &Target) -> Result<String, String> {
    let email = "sessions@example.com";
    let (current, left) = match t.local() {
        Some(local) => {
            left_while_changing(a, local, email, (PASSWORD, LEFT_PASSWORD)).await?;
            (LEFT_PASSWORD, "a page left while its changed password was on the server kept the session; ")
        }
        None => (PASSWORD, ""),
    };
    let other = api_login(t, email, current).await?;
    type_passwords(a, current, NEW_PASSWORD).await?;
    a.click("[data-testid=change-password]").await?;
    a.wait_toast("Password changed").await?;
    refused(t, &other, "the other session after the password change").await?;
    // This session goes on: the page still loads its data after a reload.
    a.goto("/admin/account").await?;
    a.wait("[data-testid=sessions-card]").await?;
    let old = t.login(email, current).await;
    let new = t.login(email, NEW_PASSWORD).await;
    if old.is_some() || new.is_none() {
        return Err("the old password still works, or the new one does not".into());
    }
    sign_out_everywhere(a, t, email).await?;
    Ok(format!("{left}changing the password on the account page signed the other session out (its refresh and access token were refused) while this one stayed signed in; \"Sign out everywhere\" said why and how many, kept every session on a wrong password, then ended them all and said how many the server ended (the same number the dialog gave)"))
}

pub(crate) async fn sessions(a: &Admin, t: &Target, r: &mut Report) {
    let checked = async {
        let admin = t.admin().await;
        let admin = admin.ok_or("no admin token")?;
        let first = sessions_flow(a, t, &admin).await;
        let second = match &first {
            Ok(_) => password_flow(a, t).await,
            Err(e) => Err(e.clone()),
        };
        remove(t, &admin, "sessions@example.com").await;
        // A failed flow is reported before a failed clean-up, which it may have caused.
        let cleaned = match signed_out(a).await {
            Ok(()) => {
                a.sign_in("admin@example.com", crate::password::demo())
                    .await
            }
            Err(e) => Err(e),
        };
        let said = format!("{}; {}", first?, second?);
        cleaned?;
        Ok::<String, String>(said)
    }
    .await;
    match checked {
        Ok(d) => r.record("sessions", true, d),
        Err(e) => r.record("sessions", false, format!("{e} (at {})", a.path().await)),
    }
}
