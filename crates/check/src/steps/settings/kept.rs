//! The project settings a step changes are put back however the step ends (issue #463). A step that saves a shared setting (the
//! default language, the shortest password, the sign-in picture, the lock) runs inside [`kept`]: the settings are read first, the
//! step runs, and every field it changed is written back as it was found, also when the step failed half way. Before this, a step
//! that failed after saving left the admin in Arabic and passwords at 20 characters, and the steps after it failed for that.

use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{Map, Value};
use std::future::Future;

/// Run `step` and put back every setting it changed. The step's own fault comes first; a fault of putting back is added to it, and
/// fails a step that passed, so a setting left behind is never silent.
pub async fn kept<T>(
    t: &Target,
    step: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let admin = admin_token(t).await?;
    let before = read(t, &admin).await?;
    let seen = step.await;
    let back = put_back(t, &admin, &before).await;
    joined(seen, back)
}

/// A token of the administrator, or why the sign-in failed.
async fn admin_token(t: &Target) -> Result<String, String> {
    let body = serde_json::json!({"email": "admin@example.com", "password": crate::password::demo()});
    let r = t.call(Request::new("POST", "/auth/login").body(body)).await;
    let token = r.data().get("access_token").filter(|v| v.is_string());
    // A sign-in that answered 200 may hold a token in its text: that text is never reported.
    let text = if r.status == 200 { "" } else { r.text.as_str() };
    let token = read_of("sign in as the administrator to read the settings", r.status, token, text)?;
    Ok(token.as_str().unwrap_or_default().to_string())
}

/// The settings as the administrator reads them, or why they could not be read.
async fn read(t: &Target, admin: &str) -> Result<Value, String> {
    let r = t
        .call(Request::new("GET", "/settings").token(Some(admin)))
        .await;
    let found = Some(r.data()).filter(|d| d.is_object());
    read_of("read the settings", r.status, found, &r.text)
}

/// The value an answer holds, or why there is none: what could not be done, with the status and the (cut) text of the answer,
/// so the report says the reason (review of issue #446).
pub fn read_of(what: &str, status: u16, found: Option<&Value>, text: &str) -> Result<Value, String> {
    match found {
        Some(v) if status == 200 => Ok(v.clone()),
        _ => Err(format!("could not {what}: {status} {}", text.trim().chars().take(200).collect::<String>())),
    }
}

/// Write back what changed since `before` (nothing is sent when nothing changed).
async fn put_back(t: &Target, admin: &str, before: &Value) -> Result<(), String> {
    let now = read(t, admin).await?;
    let Some(body) = changed_back(before, &now) else {
        return Ok(());
    };
    save(t, admin, body).await
}

/// Save `body` with `PATCH /settings` as the administrator; the error holds the answer when it is not 200.
pub async fn save(t: &Target, admin: &str, body: Value) -> Result<(), String> {
    let r = t
        .call(Request::new("PATCH", "/settings").token(Some(admin)).body(body))
        .await;
    if r.status == 200 {
        Ok(())
    } else {
        Err(format!("{} {}", r.status, r.text))
    }
}

/// The body that puts back the fields of `before` whose value is different `now`; None when nothing changed or `before` is no
/// reading of the settings (then there is nothing known to put back).
pub fn changed_back(before: &Value, now: &Value) -> Option<Value> {
    let before = before.as_object()?;
    let back: Map<String, Value> = before
        .iter()
        .filter(|(k, v)| now.get(k.as_str()) != Some(*v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    (!back.is_empty()).then_some(Value::Object(back))
}

/// The step's result with the fault of putting the settings back added to it (never hiding the step's own fault).
pub fn joined<T>(seen: Result<T, String>, back: Result<(), String>) -> Result<T, String> {
    match (seen, back) {
        (Err(e), Err(b)) => Err(format!("{e}; the settings could not be put back either: {b}")),
        (Ok(_), Err(b)) => Err(format!("the settings could not be put back: {b}")),
        (seen, Ok(())) => seen,
    }
}

/// Like [`kept`], for a step that drives the admin browser `a` (review of issue #463): when the step failed, the settings are
/// put back first, then the admin page is loaded again and signed in again when it shows the sign-in page. Without this the
/// browser stayed in Arabic or signed out, and the next step, which gets to its page by clicking, failed for that.
pub async fn kept_page<T>(
    t: &Target,
    a: &Admin,
    step: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let seen = kept(t, step).await;
    let at = if seen.is_err() { a.path().await } else { String::new() };
    reopened(seen, at, || reopen(a)).await
}

/// Load the admin again as a fresh page and sign in when the sign-in page shows.
async fn reopen(a: &Admin) -> Result<(), String> {
    a.goto("/admin/").await?;
    a.wait_loaded("[data-testid=app-header], [data-testid=login-email]")
        .await?;
    if a.count("[data-testid=login-email]").await > 0 {
        a.sign_in("admin@example.com", crate::password::demo()).await?;
    }
    Ok(())
}

/// The step's result; a failed step says the page `at` where it failed, and `reopen` runs only then (its fault is added).
pub async fn reopened<T, Fut: Future<Output = Result<(), String>>>(
    seen: Result<T, String>,
    at: String,
    reopen: impl FnOnce() -> Fut,
) -> Result<T, String> {
    let Err(e) = seen else {
        return seen;
    };
    let e = format!("{e} (at {at})");
    match reopen().await {
        Ok(()) => Err(e),
        Err(b) => Err(format!("{e}; the admin page could not be opened again: {b}")),
    }
}

#[cfg(test)]
#[path = "kept_sites_tests.rs"]
mod sites;

#[cfg(test)]
#[path = "kept_tests.rs"]
pub(crate) mod tests;
