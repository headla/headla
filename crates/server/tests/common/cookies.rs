//! Helpers for the refresh-cookie tests: the cookie name, a same-origin admin request,
//! and signing in the way the web admin does.

use super::{send_with, Answer, Services};
use headla_testkit::EDITOR_PW;
use serde_json::{json, Value};

pub const NAME: &str = "__Host-headla_refresh";
/// The project is served over HTTPS, so the cookie has the `__Host-` prefix.
pub const HTTPS: &str = "https://cms.example.com";
pub const SAME_ORIGIN: [(&str, &str); 3] = [
    ("x-headla-csrf", "1"),
    ("host", "cms.example.com"),
    ("sec-fetch-site", "same-origin"),
];

/// The refresh token a `Set-Cookie` header holds, if it sets one.
pub fn cookie_of(a: &Answer) -> Option<String> {
    a.header("set-cookie")
        .iter()
        .find_map(|c| c.strip_prefix(&format!("{NAME}=")))
        .and_then(|rest| rest.split(';').next())
        .filter(|v| !v.is_empty())
        .map(String::from)
}

pub async fn post(
    s: &Services,
    path: &str,
    body: Value,
    cookie: Option<&str>,
    csrf: bool,
) -> Answer {
    let jar = cookie.map(|c| format!("{NAME}={c}"));
    let mut headers: Vec<(&str, &str)> = if csrf { SAME_ORIGIN.to_vec() } else { vec![] };
    if let Some(j) = &jar {
        headers.push(("cookie", j));
    }
    send_with(s, "POST", path, None, body, &headers).await
}

/// Sign in as the editor the way the admin does: `session: cookie`.
pub async fn admin_login(s: &Services, remember: bool, old: Option<&str>) -> Answer {
    let body = json!({"email": "editor@example.com", "password": EDITOR_PW,
                      "session": "cookie", "remember": remember});
    post(s, "/auth/login", body, old, true).await
}

/// A same-origin admin request from a browser that names itself with `agent` (issue #418), with the refresh cookie when there is one.
pub async fn as_browser(
    s: &Services,
    path: &str,
    body: Value,
    cookie: Option<&str>,
    agent: &str,
) -> Answer {
    let jar = cookie.map(|c| format!("{NAME}={c}"));
    let mut headers: Vec<(&str, &str)> = SAME_ORIGIN.to_vec();
    headers.push(("user-agent", agent));
    if let Some(j) = &jar {
        headers.push(("cookie", j));
    }
    send_with(s, "POST", path, None, body, &headers).await
}
