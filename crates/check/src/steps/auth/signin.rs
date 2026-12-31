//! Issue #38: every sign-in failure looks the same (an unknown email, a wrong
//! password, a suspended account), too many tries are slowed down with a clear
//! message, and the real reason is in the activity list.

use super::login_panel::names_the_version;
use crate::driver::Admin;
use crate::report::Report;
use crate::steps::ui::faults::measured::light_shots;
use crate::target::{Request, Response, Target};
use serde_json::json;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("signin", 10)];

const MESSAGE: &str = "Incorrect email or password.";

/// Try to sign in through the page; the message it shows.
async fn page_error(a: &Admin, email: &str, password: &str) -> Result<String, String> {
    a.goto("/admin/").await?;
    a.wait("[data-testid=login-card]").await?;
    a.type_into("[data-testid=login-email]", email).await?;
    a.type_into("[data-testid=login-password]", password)
        .await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=login-error]").await?;
    a.text("[data-testid=login-error]").await
}

async fn api_login(t: &Target, email: &str, password: &str) -> Response {
    let body = json!({"email": email, "password": password});
    t.call(Request::new("POST", "/auth/login").body(body)).await
}

/// A suspended account (made and removed here, so other steps see the same users).
async fn suspended_user(t: &Target, admin: &str) -> Result<String, String> {
    let made = t
        .call(
            Request::new("POST", "/users").token(Some(admin)).body(
                json!({"email": "suspended-check@example.com", "password": "suspended-check-pass-1"}),
            ),
        )
        .await;
    let id = made.data()["id"].as_str().unwrap_or("").to_string();
    let patch = Request::new("PATCH", &format!("/users/{id}"))
        .token(Some(admin))
        .body(json!({"status": "suspended"}));
    if id.is_empty() || t.call(patch).await.status != 200 {
        return Err(format!("could not make a suspended user: {}", made.text));
    }
    Ok(id)
}

/// Unknown email, wrong password and suspended account: the same status and body.
async fn same_answers(t: &Target, admin: &str) -> Result<String, String> {
    let id = suspended_user(t, admin).await?;
    let tries = [
        ("unknown", "nobody-here@example.com", "some password 1"),
        ("wrong password", "author@example.com", "not the password"),
        (
            "suspended",
            "suspended-check@example.com",
            "suspended-check-pass-1",
        ),
    ];
    let mut answers = vec![];
    for (what, email, password) in tries {
        answers.push((what, api_login(t, email, password).await));
    }
    let remove = Request::new("DELETE", &format!("/users/{id}")).token(Some(admin));
    t.call(remove).await;
    let first = &answers[0].1;
    for (what, a) in &answers {
        if a.status != 401 || a.text != first.text || !a.text.contains(MESSAGE) {
            return Err(format!(
                "{what} answered {} {} (the unknown email answered {})",
                a.status, a.text, first.text
            ));
        }
    }
    Ok("an unknown email, a wrong password and a suspended account all answer 401 with the same body".into())
}

/// The page shows the same words for an unknown email and a wrong password.
async fn same_words(a: &Admin) -> Result<String, String> {
    let unknown = page_error(a, "nobody-here@example.com", "some password 1").await?;
    let wrong = page_error(a, "admin@example.com", "not the password").await?;
    if unknown != MESSAGE || wrong != MESSAGE {
        return Err(format!(
            "the page said \"{unknown}\" for an unknown email and \"{wrong}\" for a wrong password"
        ));
    }
    Ok(format!("the sign-in page says \"{wrong}\" for both"))
}

/// Five wrong tries lock the email for a minute (the fifth sets the lock, issue #749), and the page says how long.
async fn slowed_down(t: &Target, a: &Admin) -> Result<String, String> {
    let email = "locked-check@example.com";
    for _ in 0..5 {
        let r = api_login(t, email, "wrong password").await;
        if r.status != 401 {
            return Err(format!(
                "a wrong try answered {} before the limit",
                r.status
            ));
        }
    }
    let r = api_login(t, email, "wrong password").await;
    let said = page_error(a, email, "wrong password").await?;
    let want = "Too many attempts. Try again in 1 minute.";
    if r.status != 429 || !r.text.contains(want) || said != want {
        return Err(format!(
            "after five tries: {} {}; the page said \"{said}\"",
            r.status, r.text
        ));
    }
    Ok(format!(
        "five wrong tries lock: the next answers 429 and the page says \"{said}\""
    ))
}

/// The real reasons are in the activity list, and no password is.
async fn in_activity(t: &Target, admin: &str) -> Result<String, String> {
    let r = t
        .call(Request::new("GET", "/activity?action=login_failed&limit=50").token(Some(admin)))
        .await;
    let reasons = |reason: &str| r.text.matches(&format!("\"reason\":\"{reason}\"")).count();
    let (unknown, wrong, idle) = (
        reasons("unknown_email"),
        reasons("wrong_password"),
        reasons("account_not_active"),
    );
    if unknown == 0 || wrong == 0 || idle == 0 || r.text.contains("not the password") {
        return Err(format!(
            "activity shows {unknown} unknown, {wrong} wrong password, {idle} not active; or it holds a password"
        ));
    }
    Ok(format!(
        "the activity list holds the real reasons ({unknown} unknown email, {wrong} wrong password, {idle} suspended) and no password"
    ))
}

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let admin = t.admin_token().await?;
    let api = same_answers(t, &admin).await?;
    let words = same_words(a).await?;
    let slow = slowed_down(t, a).await?;
    let log = in_activity(t, &admin).await?;
    let root = from_the_root(a).await?;
    Ok(format!("{api}; {words}; {slow}; {log}; {root}"))
}

/// The look of a page for someone signed out, as a list of faults: the brand, the title and the words under it start at one edge.
pub(super) const SIGNED_OUT_LOOK: &str = "(() => { const at = s => document.querySelector(s).getBoundingClientRect(), out = []; \
    const title = at('.auth-title'), under = at('.auth-subtitle'), form = at('.auth-form'); \
    if (Math.abs(title.left - under.left) > 1 || Math.abs(title.left - form.left) > 1) out.push('the title does not start where the form does'); \
    if (document.querySelector('.auth-form footer')) out.push('the form has a footer'); return out; })()";

/// Issue #1374: someone signed out who opens the address of the server gets the sign-in page, and neither that page nor the one for a
/// forgotten password names the version. Their pictures are taken, light, at 1440 px and 390 px.
async fn from_the_root(a: &Admin) -> Result<String, String> {
    let dir = crate::shots::review_dir(1374).await?;
    for (address, card, name) in [
        ("/", "[data-testid=login-card]", "sign-in-from-the-root"),
        ("/admin/forgot-password", "[data-testid=forgot-page]", "forgotten-password"),
    ] {
        a.goto(address).await?;
        a.wait(card).await?;
        light_shots(a, &dir, name, SIGNED_OUT_LOOK).await?;
        if names_the_version(&a.text("body").await?) {
            return Err(format!("the page at {address} names the version to someone signed out"));
        }
        let path = a.path().await;
        if !path.starts_with("/admin/") {
            return Err(format!("a browser at {address} stays at {path}"));
        }
    }
    a.set_media(false, false).await?;
    a.resize(1280, 800).await?;
    a.goto("/admin/").await?;
    a.wait("[data-testid=login-card]").await?;
    Ok("the address of the server opens the sign-in page, which names no version".into())
}

pub(crate) async fn signin_errors(a: &Admin, t: &Target, r: &mut Report) {
    match checked(a, t).await {
        Ok(d) => r.record("signin", true, d),
        Err(e) => r.record("signin", false, format!("{e} (at {})", a.path().await)),
    }
}
