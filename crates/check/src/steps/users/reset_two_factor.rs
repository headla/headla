//! Issue #564: an administrator resets somebody's second factor (a lost device) through the Sessions tab of the person's page,
//! and the dialog asks for the administrator's password first. A wrong password keeps the dialog open with the error on the
//! password field; the right one turns the second factor off. The administrator's own page offers no reset.
//!
//! Issue #791: an administrator with two-factor sign-in on gets the code field in the dialog, the text names the code, and a code
//! alone (no password) resets the person's second factor.
//!
//! The closest step is `user` (userpage.rs): it opens the Sessions tab, but the file is near the 300-line limit and this step
//! needs a person of its own with two-factor sign-in on.

use crate::driver::Admin;
use crate::steps::auth::accounts::{api_login, make_user, PASSWORD};
use crate::steps::mail::mailflows::{remove, signed_out};
use crate::target::{Request, Target};
use headla::libs::services::auth::twofactor::current_code;
use serde_json::json;

crate::steps::auto_step!("reset-two-factor", 442, |c, r| {
    let Some(a) = c.admin else { return };
    match checked(a, c.target).await {
        Ok(d) => r.record("reset-two-factor", true, d),
        Err(e) => r.record("reset-two-factor", false, format!("{e} (at {})", a.path().await)),
    }
});

const EMAIL: &str = "reset-two-factor@example.com";
/// The administrator with two-factor sign-in on (issue #791).
const ADMIN_EMAIL: &str = "reset-two-factor-admin@example.com";

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let admin = t.admin_token().await?;
    let id = make_user(t, &admin, EMAIL, &["editor"]).await?;
    let done = match flow(a, t, (&id, &admin)).await {
        Ok(first) => with_a_code(a, t, (&id, &admin)).await.map(|second| format!("{first}; {second}")),
        Err(e) => Err(e),
    };
    // A dialog left open (a failed check) covers the page: leave it before the clean-up.
    let _ = a.goto("/admin/account").await;
    let _ = a.clear_size().await;
    let back = back_as_admin(a).await;
    remove(t, &admin, EMAIL).await;
    remove(t, &admin, ADMIN_EMAIL).await;
    // A failed sign-in back as the demo administrator would spoil the steps after this one: it is reported first.
    back.and(done)
}

/// Whoever the browser is signed in as (the second part signs in as another administrator), it ends signed in as the demo
/// administrator again.
async fn back_as_admin(a: &Admin) -> Result<(), String> {
    signed_out(a).await?;
    a.sign_in("admin@example.com", crate::password::demo()).await
}

/// Two-factor sign-in on for `email`, through the API: setup, then a code of the secret. Gives the recovery codes.
async fn turn_on(t: &Target, email: &str) -> Result<Vec<String>, String> {
    let (access, _) = api_login(t, email, PASSWORD).await?;
    let call = |path: &str, body| Request::new("POST", path).token(Some(&access)).body(body);
    let setup = t.call(call("/auth/2fa/setup", json!({}))).await;
    let secret = setup.data()["secret"].as_str().unwrap_or("").to_string();
    let code = current_code(&secret).await.ok_or("no code for the secret")?;
    let on = t.call(call("/auth/2fa/enable", json!({"code": code}))).await;
    if on.status != 200 {
        return Err(format!("could not turn two-factor sign-in on: {} {}", on.status, on.text));
    }
    if api_login(t, email, PASSWORD).await.is_ok() {
        return Err(format!("a password alone signs {email} in although two-factor sign-in is on"));
    }
    let codes = on.data()["recovery_codes"].as_array().cloned().unwrap_or_default();
    Ok(codes.iter().filter_map(|c| c.as_str().map(String::from)).collect())
}

async fn flow(a: &Admin, t: &Target, (id, admin): (&str, &str)) -> Result<String, String> {
    turn_on(t, EMAIL).await?;
    a.goto(&format!("/admin/users/{id}")).await?;
    a.click("[data-testid=tab-sessions]").await?;
    a.click("[data-testid=reset-two-factor]").await?;
    a.wait("[data-testid=reauth-modal] [data-testid=reauth-password]").await?;
    look(a, "reset-two-factor").await?;
    a.type_into("[data-testid=reauth-password]", "not the admin password 1").await?;
    // The dialog sits under the users form, which silences its fields: the refusal is still said once in the assertive region (issue #755).
    a.watch_said().await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait("[data-testid=reauth-password-error]").await?;
    a.expect_said(&["That is not your password."]).await?;
    if api_login(t, EMAIL, PASSWORD).await.is_ok() {
        return Err("a wrong password of the administrator turned the second factor off".into());
    }
    a.set_value("[data-testid=reauth-password]", crate::password::demo()).await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait_toast("Two-factor sign-in is off for this person").await?;
    a.wait_until("the dialog closed", "!document.querySelector('[data-testid=reauth-modal]')").await?;
    api_login(t, EMAIL, PASSWORD).await.map_err(|e| format!("after the reset, {e}"))?;
    own_page(a, t, admin).await?;
    Ok("the reset dialog asked for the administrator's password; a wrong one kept it open with the error on the password field and changed nothing; the right one turned the person's second factor off (a password alone signs them in again); the administrator's own page offers no reset".into())
}

/// The last word of the dialog's text sits on a line with another word (issue #791: "you." stood alone).
const LONE_WORD: &str = "(() => { const t = document.querySelector('[data-testid=reauth-modal] p').firstChild; const s = t.textContent.trimEnd(); \
    const last = s.lastIndexOf(' '), before = s.lastIndexOf(' ', last - 1); const top = (a, b) => { const r = document.createRange(); \
    r.setStart(t, a); r.setEnd(t, b); return r.getBoundingClientRect().top; }; return top(before + 1, last) !== top(last + 1, s.length); })()";
/// The space from the code boxes to the text of the recovery-code link, and from that text to the buttons ([] without the link).
const SWITCH_GAPS: &str = "(() => { const b = document.querySelector('[data-testid=reauth-code-switch]'); if (!b) return []; \
    const r = document.createRange(); r.selectNodeContents(b); const text = r.getBoundingClientRect(); \
    const boxes = document.querySelector('[data-testid=reauth-modal] .pin').getBoundingClientRect(); \
    const foot = document.querySelector('[data-testid=reauth-modal] .modal-foot').getBoundingClientRect(); \
    return [text.top - boxes.bottom, foot.top - text.bottom]; })()";

/// The dialog's two buttons have one height, at least 44 px on a phone, where they are as wide as each other; screenshots at 1440 and 390 px.
async fn look(a: &Admin, shot: &str) -> Result<(), String> {
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        a.wait("[data-testid=reauth-confirm]").await?;
        let sizes: Vec<f64> = a
            .eval("[...document.querySelectorAll('[data-testid=reauth-modal] .modal-foot button')].map(b => b.getBoundingClientRect().height)")
            .await?;
        let same = sizes.len() == 2 && (sizes[0] - sizes[1]).abs() < 0.5;
        if !same || (width == 390 && sizes.iter().any(|h| *h < 44.0)) {
            return Err(format!("the dialog's buttons at {width} px are {sizes:?} px high (want two of one height, 44 or more on a phone)"));
        }
        // On a phone the two buttons share the row in halves (issue #1061).
        let widths: Vec<f64> = a
            .eval("[...document.querySelectorAll('[data-testid=reauth-modal] .modal-foot button')].map(b => b.getBoundingClientRect().width)")
            .await?;
        if width == 390 && (widths[0] - widths[1]).abs() > 1.0 {
            return Err(format!("the dialog's buttons at {width} px are {widths:?} px wide (want two of one width on a phone)"));
        }
        let (lone, gaps): (bool, Vec<f64>) = (a.eval(LONE_WORD).await?, a.eval(SWITCH_GAPS).await?);
        if lone {
            return Err(format!("the dialog's text leaves its last word alone on a line at {width} px"));
        }
        if let [above, below] = gaps[..] {
            if (above - below).abs() > 8.0 {
                return Err(format!("at {width} px the recovery-code link is {above} px under the code boxes and {below} px over the buttons (want within 8 px)"));
            }
        }
        if let Some(path) = crate::env::review_shot(&format!("{shot}-{width}")) {
            a.screenshot(&path).await?;
        }
    }
    a.resize(1440, 900).await
}

/// The administrator's own page has no reset (it goes through their account page, with the password and a code).
async fn own_page(a: &Admin, t: &Target, admin: &str) -> Result<(), String> {
    let me = t.call(Request::new("GET", "/users/me").token(Some(admin))).await;
    let own = me.data()["id"].as_str().unwrap_or("").to_string();
    a.goto(&format!("/admin/users/{own}")).await?;
    a.click("[data-testid=tab-sessions]").await?;
    a.wait("[data-testid=signout-everywhere]").await?;
    match a.count("[data-testid=reset-two-factor]").await {
        0 => Ok(()),
        n => Err(format!("the administrator's own page offers {n} reset buttons for their own second factor")),
    }
}

/// Issue #791: an administrator with two-factor sign-in on (signed in with a recovery code) resets the person again. The dialog
/// shows the code field, its text names the code, and a code alone, without the password, turns the second factor off.
async fn with_a_code(a: &Admin, t: &Target, (id, admin): (&str, &str)) -> Result<String, String> {
    turn_on(t, EMAIL).await?;
    make_user(t, admin, ADMIN_EMAIL, &["administrator"]).await?;
    let codes = turn_on(t, ADMIN_EMAIL).await?;
    let [first, second, ..] = codes.as_slice() else {
        return Err(format!("{} recovery codes for the administrator, want 10", codes.len()));
    };
    signed_out(a).await?;
    a.type_into("[data-testid=login-email]", ADMIN_EMAIL).await?;
    a.type_into("[data-testid=login-password]", PASSWORD).await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=login-otp-0]").await?;
    a.enter_code("login-otp", first).await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=app-header]").await?;
    a.goto(&format!("/admin/users/{id}")).await?;
    a.click("[data-testid=tab-sessions]").await?;
    a.click("[data-testid=reset-two-factor]").await?;
    a.wait("[data-testid=reauth-modal] [data-testid=reauth-code-0]").await?;
    let said = a.text("[data-testid=reauth-modal] p").await?;
    if !said.contains("Enter your password, or a code from your authenticator app, to confirm it's you.") {
        return Err(format!("the dialog of an administrator with two-factor sign-in on says \"{said}\", which does not name the code"));
    }
    look(a, "reset-two-factor-with-code").await?;
    a.enter_code("reauth-code", second).await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait_toast("Two-factor sign-in is off for this person").await?;
    a.wait_until("the dialog closed", "!document.querySelector('[data-testid=reauth-modal]')").await?;
    api_login(t, EMAIL, PASSWORD).await.map_err(|e| format!("after the reset with a code, {e}"))?;
    Ok("an administrator with two-factor sign-in on saw the code field and a text that names the code; a recovery code alone, without the password, reset the person's second factor".into())
}
