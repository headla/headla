//! Issue #1740: what the offer to require two-factor sign-in for administrators does when a request is slow or refused, and for a person
//! who may change only some of the settings. The page says "checked" only once its question is answered; a refused request is said, keeps
//! the notice and sends the person nowhere; a person who may read the answer but not give it sees no notice.
//!
//! The closest step is `two-factor-offer` (`two_factor_offer.rs`), which makes the accounts and calls these checks in its own flow; they
//! stand here because that file would pass 300 lines.

use super::accounts::{make_user, PASSWORD};
use super::two_factor_offer::{administrator, no_requirement, notice_is, put, requirement_is_on, start, ADMIN_EMAIL, NOTICE, SETTLED};
use super::twofactor::{codes_shown, CODES_SAVED};
use crate::driver::Admin;
use crate::steps::mail::mailflows::{remove, signed_out};
use crate::steps::users::theme_refused::{BUSY, BUSY_TEXT};
use crate::target::{Request, Target};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const LIMITED_EMAIL: &str = "offer-limited@example.com";
const FAILED: &str = "[data-testid=two-factor-offer-failed]";
const ERROR: &str = "[data-testid=toast-error]";

/// Open the start page while the question whether the offer is open waits for its answer: neither the notice nor the marker "checked"
/// may be there. The answer then brings the notice.
pub(super) async fn silent_until_answered(a: &Admin) -> Result<(), String> {
    let mut held = a.hold("/roles?*").await?;
    let opened = a.goto("/admin").await;
    let asked = opened.is_ok() && a.one_held(&mut held).await;
    let drawn = async {
        a.wait("[data-testid=app-main]").await?;
        a.frames(5).await?;
        let any = format!("document.querySelector('{SETTLED}, {NOTICE}') !== null");
        a.eval::<bool>(&any).await
    };
    let early = if asked { drawn.await } else { Ok(false) };
    a.let_go(held).await;
    opened?;
    if !asked {
        return Err("the start page never asked for the roles while the offer was open".into());
    }
    if early? {
        return Err("the page said the offer was checked before the answer had come".into());
    }
    notice_is(a, true, "the notice once the answer came").await
}

/// The question whether the offer is open is refused: that is not "nothing to offer", so the page does not say "checked". The next visit asks
/// again and shows the notice.
pub(super) async fn failed_check(a: &Admin) -> Result<(), String> {
    let mut held = a.hold("/roles?*").await?;
    let opened = a.goto("/admin").await;
    let asked = opened.is_ok() && a.one_held_by(&mut held, "GET").await;
    a.refuse(held, 503, BUSY).await;
    opened?;
    if !asked {
        return Err("the start page never asked for the roles while the offer was open".into());
    }
    a.wait(&format!("{FAILED}, {SETTLED}, {NOTICE}")).await?;
    let (settled, notices) = (a.count(SETTLED).await, a.count(NOTICE).await);
    if (settled, notices) != (0, 0) {
        return Err(format!("after a refused check the page shows {settled} markers \"checked\" and {notices} notices"));
    }
    a.goto("/admin").await?;
    notice_is(a, true, "the notice on the visit after a refused check").await
}

/// Set two-factor sign-in up on the account page after "Require it" while the save of the answer is refused, which is said there: a token
/// of the person who did it, and beside it what the checks found. The last click of the setup switches the requirement on, and only a person
/// with two-factor sign-in can switch it off again, so the person signs in through the API before that click: from there on a failure
/// still hands over the token.
pub(super) async fn set_up_unanswered(a: &Admin, t: &Target) -> Result<(String, Result<(), String>), String> {
    let mut held = a.hold("/settings").await?;
    let ready = match codes_shown(a).await {
        Ok(parts) => with_recovery(t, parts.split('|').next().unwrap_or("")).await,
        Err(e) => Err(e),
    };
    let pressed = match ready {
        Ok(_) => a.click(CODES_SAVED).await,
        Err(_) => Ok(()),
    };
    let asked = ready.is_ok() && a.one_held_by(&mut held, "PATCH").await;
    a.refuse(held, 503, BUSY).await;
    let token = ready?;
    let checked = match (pressed, asked) {
        (Err(e), _) => Err(e),
        (Ok(()), true) => said(a, "PATCH /settings").await,
        (Ok(()), false) => Err("the end of the setup never saved the answer".into()),
    };
    Ok((token, checked))
}

/// Sign the first administrator of the step in through the API with a recovery code; the token.
async fn with_recovery(t: &Target, recovery: &str) -> Result<String, String> {
    let body = json!({"email": ADMIN_EMAIL, "password": PASSWORD, "otp": recovery});
    let login = t.call(Request::new("POST", "/auth/login").body(body)).await;
    match login.data()["access_token"].as_str() {
        Some(token) if !token.is_empty() => Ok(token.to_string()),
        _ => Err(format!("the person who set it up could not sign in: {} {}", login.status, login.text)),
    }
}

/// How long the role must read "not required" before the requirement counts as off: a save the page sent before it was signed out may
/// still arrive.
const QUIET: Duration = Duration::from_secs(3);

/// The requirement is off at the end, whatever the checks found. The browser is signed out first, so the page starts no further save; when
/// that fails it is an error of its own, after the requirement is off. The requirement is switched off each time the role still has it, until
/// the role has read off for [`QUIET`].
pub(super) async fn off_for_good(a: &Admin, t: &Target, (token, role): (&str, &str)) -> Result<(), String> {
    let left = tokio::time::timeout(Duration::from_secs(60), signed_out(a)).await;
    let what = "the requirement on the Administrator role switched off again";
    let (off_since, refused) = (Mutex::new(None::<Instant>), Mutex::new(String::new()));
    let off = crate::wait::until(what, Duration::from_secs(30), || async {
        let answer: Result<(), String> = match administrator(t, token).await {
            Ok((_, false)) => {
                let since = *off_since.lock().ok()?.get_or_insert_with(Instant::now);
                return (since.elapsed() >= QUIET).then_some(());
            }
            Ok((_, true)) => no_requirement(t, (token, role)).await.and(Err("it was on and was switched off".into())),
            Err(e) => Err(e),
        };
        *off_since.lock().ok()? = None;
        *refused.lock().ok()? = answer.err().unwrap_or_default();
        None
    })
    .await;
    off.map_err(|e| format!("{e}; the last time it did not read off: {}", refused.into_inner().unwrap_or_default()))?;
    left.map_err(|_| "signing out took more than 60 s".to_string())?
}

/// Somebody else answers "Not now" while the notice is on the screen: the person who then presses "Require it" asked for the requirement, so
/// it comes on. The person signed in has two-factor sign-in; `token` is of another one who has it.
pub(super) async fn answered_meanwhile(a: &Admin, t: &Target, (token, role): (&str, &str)) -> Result<(), String> {
    no_requirement(t, (token, role)).await?;
    put(t, token, ("/settings", json!({"two_factor_offer_closed": false}))).await?;
    a.goto("/admin").await?;
    notice_is(a, true, "the notice before somebody else answers").await?;
    put(t, token, ("/settings", json!({"two_factor_offer_closed": true}))).await?;
    a.click("[data-testid=offer-yes]").await?;
    requirement_is_on(t, token).await.map_err(|e| format!("\"Require it\" after another person's \"Not now\": {e}"))?;
    notice_is(a, false, "the notice gone once the requirement is on").await
}

/// The refusal of `call` is said, in the words of the server.
async fn said(a: &Admin, call: &str) -> Result<(), String> {
    a.wait(ERROR).await.map_err(|e| format!("{call} was refused and nothing said so: {e}"))?;
    let said = a.text(ERROR).await?;
    if said.trim() != BUSY_TEXT {
        return Err(format!("{call} was refused and the message reads \"{said}\""));
    }
    Ok(())
}

/// Press "Require it" while `request` ("PATCH /settings": the method, and what the address ends with) is refused, so nothing is saved: the error is said, the notice stays and so does the page.
pub(super) async fn refused(a: &Admin, request: &str) -> Result<(), String> {
    let (method, call) = request.split_once(' ').unwrap_or(("GET", request));
    let before = a.path().await;
    let mut held = a.hold(call).await?;
    let pressed = a.click("[data-testid=offer-yes]").await;
    let asked = pressed.is_ok() && a.one_held_by(&mut held, method).await;
    a.refuse(held, 503, BUSY).await;
    pressed?;
    if !asked {
        return Err(format!("\"Require it\" never asked for {call}"));
    }
    said(a, call).await?;
    a.frames(5).await?;
    let (path, there) = (a.path().await, a.count(NOTICE).await);
    if path != before || there != 1 {
        return Err(format!("after {call} was refused the person is at {path} (was {before}) with {there} notices, not 1"));
    }
    // It goes by itself; the next refusal must bring its own.
    a.wait_until("the message to go", &format!("!document.querySelector('{ERROR}')")).await
}

/// A person who may change the roles and only some of the settings: no notice while the answer is not among them, the notice once it is.
pub(super) async fn limited_person(a: &Admin, t: &Target, admin: &str) -> Result<(), String> {
    let made = send(t, admin, "/roles", json!({"name": "Offer limited"})).await?;
    let role = made["id"].as_str().unwrap_or_default().to_string();
    let seen = limited_sees(a, t, (admin, &role)).await;
    remove(t, admin, LIMITED_EMAIL).await;
    let gone = t.call(Request::new("DELETE", &format!("/roles/{role}")).token(Some(admin))).await;
    seen?;
    match gone.status {
        204 => Ok(()),
        other => Err(format!("the limited role was not removed: {other} {}", gone.text)),
    }
}

async fn limited_sees(a: &Admin, t: &Target, (admin, role): (&str, &str)) -> Result<(), String> {
    let grant = |on: &str, privilege: &str, columns: Value| json!({"role": role, "collection": on, "privilege": privilege, "effect": "allow", "columns": columns});
    for (on, privilege) in [("headla:roles", "select"), ("headla:roles", "update"), ("headla:settings", "select")] {
        send(t, admin, "/permissions", grant(on, privilege, Value::Null)).await?;
    }
    make_user(t, admin, LIMITED_EMAIL, &[role]).await?;
    for (fields, shown, why) in [
        (json!(["project_name"]), false, "no notice for a person who may not give the answer"),
        (json!(["project_name", "two_factor_offer_closed"]), true, "the notice once the person may give the answer"),
    ] {
        send(t, admin, "/permissions", grant("headla:settings", "update", fields)).await?;
        start(a, LIMITED_EMAIL).await?;
        notice_is(a, shown, why).await?;
    }
    Ok(())
}

/// Make something through the API; what was made.
async fn send(t: &Target, token: &str, path: &str, body: Value) -> Result<Value, String> {
    let r = t.call(Request::new("POST", path).token(Some(token)).body(body)).await;
    match r.status {
        200..300 => Ok(r.data().clone()),
        other => Err(format!("POST {path}: {other} {}", r.text)),
    }
}
