//! The two halves of a sign-in with a provider in the browser (issue #127): `POST /auth/{provider}/start` answers with the address to send
//! the person to and a cookie that ties the flow to this browser; `GET /auth/{provider}/callback` is where the provider sends the browser
//! back. The callback never answers with tokens in the address or the body: it sets the refresh cookie and sends the browser on to the
//! admin, or leaves a one-time ticket in the fragment (never sent to a server) for the next step.

use crate::auth::handlers::sign_in::browser_signed_in;
use crate::http::cookie;
use crate::http::error::ApiResult;
use crate::http::problem::Problem;
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use headla_core::ApiError as CoreError;
use headla_services::{AuthService, Begun, Finished, Intent, Params};
use headla_wire::providers::{Redirect, NO_ADMIN};
use serde_json::Value;

/// Where the browser lands when a flow ends: the admin, with what the admin needs to carry on.
const LANDING: &str = "/admin/";

/// The answer of a start: the address, and the cookie that ties the flow to this browser.
pub(super) fn begun(s: &AppState, b: &Begun) -> Reply {
    let name = cookie::flow_name(&s.services.ctx.public_url);
    let body = Redirect {
        redirect: b.url.clone(),
    };
    Reply::data(serde_json::to_value(body).unwrap_or(Value::Null)).with(vec![
        (
            "set-cookie",
            cookie::flow_set(name, &b.binding, AuthService::FLOW_SECONDS),
        ),
        ("cache-control", "no-store".into()),
    ])
}

/// Start signing in with a provider (the admin's "Continue with ..." button).
pub(super) async fn start(s: &AppState, id: &str, body: Option<Value>) -> ApiResult<Reply> {
    let remember = body
        .as_ref()
        .and_then(|b| b["remember"].as_bool())
        .unwrap_or(true);
    let b = s
        .services
        .auth
        .begin_provider(id, Intent::SignIn, None, remember)
        .await?;
    Ok(begun(s, &b))
}

/// What the provider sent back to the browser: sign in, link, or prove again, and send the browser on. A sign-in that did
/// not finish sends it on too; the `Result` is the one of every handler of this module.
pub(super) async fn callback(
    s: &AppState,
    id: &str,
    from: headla_services::Origin,
    headers: &HeaderMap,
    query: &[(String, String)],
) -> ApiResult<Reply> {
    let get = |k: &str| {
        query
            .iter()
            .find(|(n, _)| n == k)
            .map_or(String::new(), |(_, v)| v.clone())
    };
    let params = Params {
        code: get("code"),
        state: get("state"),
        error: get("error"),
    };
    let flow_cookie = cookie::flow_name(&s.services.ctx.public_url);
    let binding = cookie::read(headers, flow_cookie).unwrap_or_default();
    let ip = from.ip.clone();
    let done = s
        .services
        .auth
        .finish_provider(id, (&params, &binding), from)
        .await;
    let mut extra = at_the_end(s);
    let to = match done {
        Ok(Finished::Tokens(t)) => match browser_signed_in(s, headers, &t, ip.as_deref()).await {
            Ok((_, given)) => {
                extra.extend(given.into_iter().filter(|h| h.0 == "set-cookie"));
                Reply::Redirect(LANDING.to_string())
            }
            Err(e) => not_finished(&e),
        },
        Ok(Finished::Pending(ticket)) => Reply::Redirect(format!("{LANDING}#pending={ticket}")),
        Ok(Finished::Fresh(ticket)) => Reply::Redirect(format!("{LANDING}#fresh={ticket}")),
        Ok(Finished::Linked(provider)) => {
            Reply::Redirect(format!("{LANDING}?linked={}", clean(&provider)))
        }
        Err(e) => not_finished(&e),
    };
    Ok(to.with(extra))
}

/// What every answer to a browser that comes back from a provider carries: the flow is over, and its address (which can hold the code) is
/// neither stored nor sent on.
fn at_the_end(s: &AppState) -> Vec<(&'static str, String)> {
    let flow_cookie = cookie::flow_name(&s.services.ctx.public_url);
    vec![
        ("set-cookie", cookie::flow_clear(flow_cookie)),
        ("cache-control", "no-store".into()),
        ("referrer-policy", "no-referrer".into()),
    ]
}

/// A layer around the check of the query (`middleware::given_once`), which runs before [`callback`]: when it refuses the address a
/// provider sent the browser to, the person lands in the admin like after every sign-in that did not finish, not on a problem document.
pub async fn land_when_refused(State(s): State<AppState>, req: Request, next: Next) -> Response {
    let ours = req.method() == Method::GET && is_callback(&s, req.uri().path());
    let response = next.run(req).await;
    // `callback` itself always sends the browser on, so a 400 is the check's.
    if ours && response.status() == StatusCode::BAD_REQUEST {
        let refused = CoreError::invalid_query("a parameter is given twice");
        return not_finished(&refused).with(at_the_end(&s)).into_response();
    }
    response
}

/// Is this the address a provider sends the browser back to?
fn is_callback(s: &AppState, path: &str) -> bool {
    let id = path.strip_prefix("/auth/");
    id.and_then(|rest| rest.strip_suffix("/callback"))
        .is_some_and(|id| s.services.auth.is_provider(id))
}

/// Where a sign-in that did not finish lands. A refusal (403) is still a security event, as on every other route.
fn not_finished(e: &CoreError) -> Reply {
    let to = format!("{LANDING}?sign_in_error={}", why(e));
    match e {
        CoreError::ForbiddenBecause(_) => Reply::Refused(to, Box::new(Problem::of(e))),
        _ => Reply::Redirect(to),
    }
}

/// A provider id is a word of the registry: keep nothing else in the address.
fn clean(id: &str) -> String {
    id.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

/// What the admin may tell the person: that their roles do not let them use the admin (issue #1334), that the account refused them for
/// another reason (the admin then says what to do), or that the sign-in just did not finish.
fn why(e: &CoreError) -> &'static str {
    match e {
        _ if AuthService::is_panel_refusal(e) => NO_ADMIN,
        CoreError::ForbiddenBecause(_) | CoreError::Conflict(_) => "refused",
        _ => "failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::problem::Unsent;

    // The closest tests are in `crates/server/tests/provider_sign_in.rs`, which walk a browser through a provider; the merge gate
    // does not run the tests of that crate for a change here.
    #[test]
    fn only_a_refused_sign_in_keeps_its_problem_for_the_security_event() {
        let answer = |e: CoreError| {
            let r = not_finished(&e).into_response();
            let to = r.headers()["location"].to_str().unwrap_or("").to_string();
            (to, r.extensions().get::<Unsent>().map(|u| u.0.code))
        };
        let refused = answer(CoreError::ForbiddenBecause("Not from here.".into()));
        let to = "/admin/?sign_in_error=refused".to_string();
        assert_eq!(refused, (to.clone(), Some("PERMISSION_DENIED")));
        assert_eq!(answer(CoreError::conflict("Linked.")), (to, None));
        // The switch "May use the admin" has a reason of its own (issue #1334): the advice of the other refusals is wrong for it.
        let panel = answer(CoreError::ForbiddenBecause(
            "This account may not use the admin.".into(),
        ));
        let to = "/admin/?sign_in_error=no_admin".to_string();
        assert_eq!(panel, (to, Some("PERMISSION_DENIED")));
        let failed = answer(CoreError::invalid_token());
        assert_eq!(failed, ("/admin/?sign_in_error=failed".into(), None));
    }
}
