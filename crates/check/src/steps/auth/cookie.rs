//! Issue #58: the session of the web admin. No authentication data sits in `localStorage` or
//! `sessionStorage`; the refresh token is an `HttpOnly`, `Secure`, `SameSite=Strict` `__Host-`
//! cookie that scripts cannot read; a reload signs in again through that cookie alone; a
//! refresh without the custom header is refused; a token in the URL is not read; the admin
//! answers with its security headers; and the Sign out button ends the session and removes the
//! cookie (the `Clear-Site-Data` header is checked by the server tests).

use super::outside_admin::server_refusals;
use super::renewal_race::{leaving, raced_while_renewing, waiting_for_lock};
use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;
use headla::Started;
use serde_json::Value;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("cookie", 30)];

/// The cookie's name: with the `__Host-` prefix over HTTPS, without it at an `http://` address
/// (browsers refuse a prefixed cookie over plain http, even on localhost).
async fn cookie_name(a: &Admin) -> Result<&'static str, String> {
    let protocol: String = a.eval("location.protocol").await?;
    Ok(if protocol == "https:" {
        "__Host-headla_refresh"
    } else {
        "headla_refresh"
    })
}

/// Every key and value of both storages, as JSON.
const STORAGE: &str =
    "JSON.stringify([Object.entries(localStorage), Object.entries(sessionStorage)])";

/// What looks like a credential: a key that names one, or a value that is a token (a JWT, an API
/// token or a 64-character hexadecimal refresh token). The admin's own settings, such as the
/// layout of a table, are allowed.
fn credential_in(storage: &str) -> Option<String> {
    let entries: Vec<Vec<(String, String)>> = serde_json::from_str(storage).ok()?;
    for (key, value) in entries.into_iter().flatten() {
        let lower = key.to_lowercase();
        let named = ["token", "session", "refresh", "jwt", "password", "bearer"]
            .iter()
            .any(|w| lower.contains(w));
        let hex = value.len() >= 64
            && value
                .split(|c: char| !c.is_ascii_hexdigit())
                .any(|run| run.len() >= 64);
        if named || value.contains("eyJ") || value.contains("hla_") || hex {
            return Some(format!("key \"{key}\""));
        }
    }
    None
}

async fn storage_is_clean(a: &Admin) -> Result<String, String> {
    let all: String = a.eval(STORAGE).await?;
    match credential_in(&all) {
        Some(found) => Err(format!("authentication data in the page storage: {found}")),
        None => {
            let n = serde_json::from_str::<Vec<Vec<Value>>>(&all)
                .map(|v| v.iter().map(Vec::len).sum::<usize>())
                .unwrap_or(0);
            Ok(format!("{n} entries of the admin's own settings"))
        }
    }
}

/// A `fetch` from the page that answers `status~header~header…` for the given header names. It
/// reads the body: a response nobody reads keeps its connection busy, and the browser allows six.
pub(super) fn fetch(path: &str, init: &str, headers: &[&str]) -> String {
    let names: Vec<String> = headers
        .iter()
        .map(|h| format!("r.headers.get('{h}') || ''"))
        .collect();
    format!(
        "fetch('{path}', {init}).then(async r => {{ await r.arrayBuffer(); return [r.status, {}].join('~'); }})",
        names.join(", ")
    )
}

async fn cookie_flags(a: &Admin) -> Result<String, String> {
    let name = cookie_name(a).await?;
    // Over https the cookie is Secure; over plain http it is not (WebKit refuses a Secure cookie from plain http, issue #263).
    let secure = a.eval::<String>("location.protocol").await? == "https:";
    let cookies = a.page.get_cookies().await.map_err(|e| e.to_string())?;
    let c = cookies
        .iter()
        .find(|c| c.name == name)
        .ok_or_else(|| format!("no {name} cookie after sign-in"))?;
    let strict = format!("{:?}", c.same_site).contains("Strict");
    if !(c.http_only && c.secure == secure && strict && c.path == "/") {
        return Err(format!(
            "cookie flags: HttpOnly {}, Secure {} (expected {secure}), SameSite {:?}, path {}",
            c.http_only, c.secure, c.same_site, c.path
        ));
    }
    let readable: String = a.eval("document.cookie").await?;
    if readable.contains("headla") {
        return Err(format!("a script can read the cookie: {readable}"));
    }
    Ok(format!("the refresh token is the cookie {name} (HttpOnly, Secure {secure}, SameSite=Strict, path /) that document.cookie does not show"))
}

/// A reload starts with no access token: the cookie alone signs the person in again.
async fn reload_stays_signed_in(a: &Admin) -> Result<(), String> {
    a.goto("/admin/").await?;
    a.wait("[data-testid=app-header]").await
}

/// Issue #344: a page left while the server renews its session keeps the session. The session's row is locked, so the renewal of
/// the page that starts is still on the server when the page is left; the next page's renewal is held until the first one has
/// finished. The answer of the first one (with the new cookie) must reach the browser although its page is gone, or the next page
/// sends the replaced cookie and is signed out.
async fn left_while_renewing(a: &Admin, local: &Started) -> Result<String, String> {
    let (lock, next) = leaving(a, local, "/admin/content/authors").await?;
    let _ = lock.rollback().await;
    waiting_for_lock(local, 0).await;
    // The answer of the first renewal (if the browser still waits for it) arrives and sets its cookie.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    a.let_go(next).await;
    a.wait("[data-testid=app-header]")
        .await
        .map_err(|e| format!("a page left while its session was renewed: {e}"))?;
    Ok("a page left while the server renewed its session kept the session".into())
}

async fn security_headers(a: &Admin) -> Result<String, String> {
    let names = [
        "content-security-policy",
        "referrer-policy",
        "x-frame-options",
    ];
    let got: String = a.eval(&fetch("/admin/", "{}", &names)).await?;
    let parts: Vec<&str> = got.split('~').collect();
    let (csp, referrer, frame) = (parts.get(1), parts.get(2), parts.get(3));
    let ok = csp
        .is_some_and(|c| c.contains("frame-ancestors 'none'") && c.contains("default-src 'none'"))
        && referrer == Some(&"no-referrer")
        && frame == Some(&"DENY");
    if ok {
        Ok("the admin answers with a Content-Security-Policy (frame-ancestors 'none'), Referrer-Policy no-referrer and X-Frame-Options DENY".into())
    } else {
        Err(format!("admin headers: {got}"))
    }
}

/// The Sign out button ends the session on the server and the cookie goes.
async fn sign_out_button(a: &Admin) -> Result<String, String> {
    a.click("[data-testid=sign-out]").await?;
    a.wait("[data-testid=login-card]").await?;
    let left = a.page.get_cookies().await.map_err(|e| e.to_string())?;
    let name = cookie_name(a).await?;
    if left.iter().any(|c| c.name == name) {
        return Err("the refresh cookie is still there after Sign out".into());
    }
    // A reload stays on the sign-in page: the session is gone.
    a.goto("/admin/").await?;
    a.wait("[data-testid=login-card]").await?;
    storage_is_clean(a).await?;
    Ok("Sign out removed the cookie and a reload stayed on the sign-in page".into())
}

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let all = storage_is_clean(a).await?;
    let cookie = cookie_flags(a).await?;
    reload_stays_signed_in(a).await?;
    let left = match t.local() {
        Some(local) => format!(
            "{}, and {}",
            left_while_renewing(a, local).await?,
            raced_while_renewing(a, local, cookie_name(a).await?).await?
        ),
        None => "(a page left while its session is renewed is checked against a local server)".into(),
    };
    storage_is_clean(a).await?;
    let refusals = server_refusals(a).await?;
    let headers = security_headers(a).await?;
    let out = sign_out_button(a).await?;
    a.sign_in("admin@example.com", crate::password::demo())
        .await?;
    Ok(format!(
        "page storage held {all} (no authentication data), also after a reload; {cookie}; a reload signed in again through the cookie, and {left}; {refusals}; {headers}; {out}"
    ))
}

pub(crate) async fn session_cookie(a: &Admin, t: &Target, r: &mut Report) {
    match checked(a, t).await {
        Ok(d) => r.record("cookie", true, d),
        Err(e) => r.record("cookie", false, format!("{e} (at {})", a.path().await)),
    }
}
