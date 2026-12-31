//! The HTTP client for the Headla REST API (same origin). Renews the access token with the refresh token when it expires.

use super::after_save::keep_renewed;
use super::cookie_turn::{in_turn, waits_for_renewal};
use super::faults::unreached;
use super::leaving::outlives_the_page;
use super::refused::Refused;
use super::renewal::{holds, renew, renewed_from};
use super::transport::send;
use crate::app::state::{AppState, Session};
use crate::i18n::t;
use gloo_net::http::{Request, RequestBuilder};
use headla_wire::problem::Problem;
use serde_json::Value;

/// A file the admin serves itself (no sign-in needed), as text.
pub async fn text(path: &str) -> Result<String, String> {
    let resp = Request::get(path).send().await.map_err(unreached)?;
    if !resp.ok() {
        return Err(format!("{path}: {}", resp.status()));
    }
    resp.text().await.map_err(|e| e.to_string())
}

/// Percent-encode a query value.
pub fn enc(s: &str) -> String {
    crate::platform::url::encode_component(s)
}

fn builder(method: &str, path: &str) -> RequestBuilder {
    match method {
        "POST" => Request::post(path),
        "PUT" => Request::put(path),
        "PATCH" => Request::patch(path),
        "DELETE" => Request::delete(path),
        _ => Request::get(path),
    }
}

/// A request with what every call of a signed-in person carries: the custom header the server asks for on requests that use the cookie (a page
/// of another origin cannot add it; OWASP CSRF Prevention Cheat Sheet, "Custom Request Headers"), the bearer token, and the language the
/// admin is written in, so the server writes its problems and built-in names in it (issue #239).
pub(super) fn authorized(b: RequestBuilder, token: Option<&str>) -> RequestBuilder {
    let b = b
        .header("X-Headla-Csrf", "1")
        .header("Accept-Language", &crate::i18n::language());
    match token {
        Some(t) => b.header("Authorization", &format!("Bearer {t}")),
        None => b,
    }
}

/// Send one request from the browser: (status, body), the body read by `transport::body_of`. Every request goes through `transport::send`, which a unit test answers.
#[cfg_attr(test, allow(dead_code))]
pub(super) async fn browser(
    method: &str,
    path: &str,
    body: Option<&Value>,
    token: Option<&str>,
) -> Result<(u16, Value), String> {
    let b = authorized(
        builder(method, path).header("Accept", "application/json"),
        token,
    );
    let request = match body {
        Some(v) => b.json(v),
        None => b.build(),
    }
    .map_err(|e| e.to_string())?;
    let request = if outlives_the_page(method, path, body) {
        crate::platform::fetch::outliving_the_page(request)
    } else {
        request
    };
    let resp = request.send().await.map_err(unreached)?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    Ok((status, super::transport::body_of(text)))
}

/// The problem an error answer holds (an empty one when the body is not a problem).
pub fn problem_of(v: &Value) -> Problem {
    Problem::read_leniently(v)
}

/// (code, message) of an RFC 9457 problem: the `code` member, and the message
/// to show: the field messages when several fields are wrong, else `detail`
/// (then `title`).
fn error_of(p: &Problem) -> (String, String) {
    let message = p
        .message()
        .unwrap_or_else(|| t!("api-client-something-went-wrong"));
    (p.code.clone(), message)
}

/// The sign-in endpoints that need no session: a 401 there is an answer, not an expired token.
fn is_public_auth(path: &str) -> bool {
    matches!(
        path,
        "/auth/login"
            | "/auth/refresh"
            | "/auth/logout"
            | "/auth/password/forgot"
            | "/auth/password/set"
    )
}

/// One request without the renewal of an expired token: (status, body). For the sign-in,
/// which has to read the problem `code` (a code is needed) and not only its message, and the sign-out. One that sets or clears the
/// refresh cookie waits for a renewal on its way (issue #550): a sign-in before a refused renewal would lose its cookie; a sign-out before
/// a granted one would revoke only the replaced token and leave the new cookie signed in.
pub async fn raw(method: &str, path: &str, body: Option<Value>) -> Result<(u16, Value), String> {
    if !waits_for_renewal(method, path) {
        return send(method, path, body.as_ref(), None).await;
    }
    let (method, path) = (method.to_string(), path.to_string());
    in_turn(async move { send(&method, &path, body.as_ref(), None).await }).await
}

/// One request of `session` (none: nobody is signed in). One that sets or clears the refresh cookie takes its turn first and is then sent
/// with the newest token of that session; when the session ended while it waited, it is not sent. A new token its answer gives the session
/// is kept inside the turn (issue #1298), so the next request in line is sent with it and a waiting renewal has nothing to ask.
async fn send_as(
    st: AppState,
    (method, path): (&str, &str),
    body: Option<&Value>,
    session: Option<&Session>,
) -> Result<(u16, Value), String> {
    if !waits_for_renewal(method, path) {
        let token = session.map(|s| s.access_token.as_str());
        return send(method, path, body, token).await;
    }
    let (method, path) = (method.to_string(), path.to_string());
    let (body, session) = (body.cloned(), session.cloned());
    in_turn(async move {
        let Some(asked_in) = session else {
            return send(&method, &path, body.as_ref(), None).await;
        };
        let now = renewed_from(st, &asked_in).ok_or_else(|| t!("api-client-session-ended"))?;
        let answer = send(&method, &path, body.as_ref(), Some(&now.access_token)).await?;
        // Signed out, or signed in again, while it was on its way: the new token belongs to a session the page let go of.
        if holds(st, &now) {
            keep_renewed(st, (&method, &path), &answer.1);
        }
        Ok(answer)
    })
    .await
}

/// The `code` and the message of a problem body.
pub fn problem(v: &Value) -> (String, String) {
    error_of(&problem_of(v))
}

pub(super) fn refused(status: u16, v: Value) -> Result<Value, Refused> {
    if status >= 400 {
        let p = problem_of(&v);
        let (code, message) = error_of(&p);
        Err(Refused {
            status,
            ..Refused::of(code, message, &p)
        })
    } else {
        Ok(v)
    }
}

/// Call the API. Returns the whole JSON body (`{"data": …, "meta": …}`), or Null for 204. A refusal says what is wrong with each field.
pub async fn call_refused(
    st: AppState,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<Value, Refused> {
    let session = st.token();
    let (status, v) = send_as(st, (method, path), body.as_ref(), session.as_ref())
        .await
        .map_err(Refused::plain)?;
    if status == 401 && !is_public_auth(path) {
        if let Some(s) = session {
            let renewed = renew(st, &s).await.map_err(Refused::plain)?;
            let Some(fresh) = renewed else {
                return Err(Refused::plain(t!("api-client-session-ended")));
            };
            let again = send_as(st, (method, path), body.as_ref(), Some(&fresh)).await;
            let (status, v) = again.map_err(Refused::plain)?;
            return super::after_save::settled(st, (method, path), status, v).await;
        }
    }
    super::after_save::settled(st, (method, path), status, v).await
}

/// Call the API: the answer, or the message of the problem.
pub async fn call(
    st: AppState,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<Value, String> {
    call_refused(st, method, path, body)
        .await
        .map_err(|r| r.message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_sign_in_endpoints_skip_the_renewal_of_a_token() {
        for open in [
            "/auth/login",
            "/auth/refresh",
            "/auth/logout",
            "/auth/password/set",
        ] {
            assert!(is_public_auth(open), "{open}");
        }
        for signed in [
            "/auth/sessions",
            "/auth/2fa",
            "/auth/password/change",
            "/users/me",
        ] {
            assert!(!is_public_auth(signed), "{signed}");
        }
    }

    #[test]
    fn a_problem_shows_its_detail_and_code() {
        let v = json!({"type": "https://headla.com/problems/permission-denied", "title": "Permission denied",
                       "status": 403, "detail": "Your role can't do this.",
                       "code": "PERMISSION_DENIED", "errors": []});
        assert_eq!(
            error_of(&problem_of(&v)),
            (
                "PERMISSION_DENIED".to_string(),
                "Your role can't do this.".to_string()
            )
        );
    }

    #[test]
    fn several_field_errors_are_all_shown() {
        let v = json!({"detail": "2 fields are not valid.", "code": "VALIDATION_FAILED",
                       "errors": [{"field": "title", "message": "Title is empty."},
                                  {"field": "slug", "message": "Slug is taken."}]});
        assert_eq!(
            error_of(&problem_of(&v)).1,
            "Title is empty. Slug is taken."
        );
        let one = json!({"detail": "Title is empty.", "errors": [{"field": "title", "message": "Title is empty."}]});
        assert_eq!(error_of(&problem_of(&one)).1, "Title is empty.");
    }

    #[test]
    fn a_missing_detail_falls_back_to_the_title_then_a_plain_sentence() {
        assert_eq!(
            error_of(&problem_of(&json!({"title": "Token expired"}))).1,
            "Token expired"
        );
        assert_eq!(
            error_of(&problem_of(&json!("not json"))).1,
            "Something went wrong."
        );
        assert_eq!(error_of(&problem_of(&Value::Null)).0, "");
    }
}
