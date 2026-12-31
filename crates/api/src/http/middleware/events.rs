//! Security events in the server log (issue #78; OWASP Logging Cheat Sheet, "Which events to log";
//! OWASP Logging Vocabulary Cheat Sheet; REST Security Cheat Sheet, "Audit logs"; ASVS 5.0.0 V16.3.2,
//! V16.3.3 and V16.3.4). The activity list is for changes; what was *refused* is written here, as
//! one structured `tracing` event at `warn` with the target `headla::security`:
//!
//! | `event` | when | answer |
//! |---|---|---|
//! | `authz_fail` | the caller may not do this | `403 PERMISSION_DENIED`, or what a missing field gets when the caller may not know of the field (issue #1377); then `reason` says why |
//! | `authn_token_invalid` | an access token or API token was refused | `401 INVALID_TOKEN` |
//! | `session_expired` | an access token had run out | `401 TOKEN_EXPIRED` |
//! | `input_validation_fail` | a value did not pass validation, with the names of the fields | `400`, `413`, `415`; with `reason` when the answer may not name a field (issue #1428), also `403` for a saved field that was deleted since (issue #1524) |
//! | `excess_rate_limit_exceeded` | a rate limit refused the request, or the limit on the open requests of an address (issue #1859) | `429` |
//! | `sequence_fail` | a step out of order: the first-run setup or two-factor setup is not done | `403 SETUP_REQUIRED`, `SECOND_FACTOR_SETUP_REQUIRED`, `SETUP_CLOSED` |
//! | `slow_client` | the client sent its request too slowly (issue #1570) | `408 BODY_TOO_SLOW`; none when the headers did not arrive ([`headers_too_slow`]) |
//! | `business_rule_fail` | a business rule refused the request: the last superuser, a role that requires two-factor sign-in, a value that is not unique | `409 STATE_CONFLICT`, `409 DUPLICATE_VALUE` |
//!
//! The names are those of the OWASP Logging Vocabulary where it has one (`authz_fail`,
//! `input_validation_fail`, `excess_rate_limit_exceeded`, `sequence_fail`, `session_expired`);
//! `authn_token_invalid` is added in the same style for a token that is wrong, since the vocabulary's
//! `authn_token_reuse` is for a revoked one, `slow_client` for a client that holds a
//! connection without finishing its request, and `business_rule_fail` for an attempt to get past a rule
//! of the application (ASVS V16.3.3: "attempts to bypass the security controls, such as input
//! validation, business logic, and anti-automation"). Each event carries the request reference, the client
//! address, the actor (a user id, `token:<id>` for an API token, `anonymous`, or `-` when the
//! request never got that far), the method, the path, the status, the problem code and, for a validation
//! failure, the names of the fields. **Never** the token, the password or any submitted value. Every
//! value that came from the request is written through [`headla_core::log::safe`], so a line break
//! or an escape character in it cannot forge a line. Each event is also counted
//! (`GET /server/security-events`).

use crate::http::problem::{Problem, Unsent};
use crate::http::state::AppState;
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use headla_core::log::safe;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// The target of every security event, so the log filter can pick them out (`headla::security=info`).
pub const TARGET: &str = "headla::security";

/// A kind of security event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    AuthzFail,
    AuthnTokenInvalid,
    SessionExpired,
    InputValidationFail,
    ExcessRateLimitExceeded,
    SequenceFail,
    BusinessRuleFail,
    SlowClient,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::AuthzFail,
        Kind::AuthnTokenInvalid,
        Kind::SessionExpired,
        Kind::InputValidationFail,
        Kind::ExcessRateLimitExceeded,
        Kind::SequenceFail,
        Kind::BusinessRuleFail,
        Kind::SlowClient,
    ];

    /// The name in the log.
    pub fn name(self) -> &'static str {
        match self {
            Kind::AuthzFail => "authz_fail",
            Kind::AuthnTokenInvalid => "authn_token_invalid",
            Kind::SessionExpired => "session_expired",
            Kind::InputValidationFail => "input_validation_fail",
            Kind::ExcessRateLimitExceeded => "excess_rate_limit_exceeded",
            Kind::SequenceFail => "sequence_fail",
            Kind::BusinessRuleFail => "business_rule_fail",
            Kind::SlowClient => "slow_client",
        }
    }

    fn index(self) -> usize {
        Kind::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }
}

/// The event an answer is, from its status and problem code; None for an answer that is no event.
pub fn kind_of(status: u16, code: &str) -> Option<Kind> {
    match (status, code) {
        (_, "PERMISSION_DENIED") => Some(Kind::AuthzFail),
        (_, "INVALID_TOKEN") => Some(Kind::AuthnTokenInvalid),
        (_, "TOKEN_EXPIRED") => Some(Kind::SessionExpired),
        (_, "SETUP_REQUIRED" | "SETUP_CLOSED" | "SECOND_FACTOR_SETUP_REQUIRED") => {
            Some(Kind::SequenceFail)
        }
        (_, "BODY_TOO_SLOW") => Some(Kind::SlowClient),
        (429, _) => Some(Kind::ExcessRateLimitExceeded),
        (409, "STATE_CONFLICT" | "DUPLICATE_VALUE") => Some(Kind::BusinessRuleFail),
        (
            _,
            "INVALID_BODY"
            | "BODY_TOO_LARGE"
            | "ADDRESS_TOO_LONG"
            | "INVALID_QUERY_PARAMETER"
            | "VALIDATION_FAILED"
            | "UNSUPPORTED_CONTENT_TYPE",
        ) => Some(Kind::InputValidationFail),
        _ => None,
    }
}

static COUNTS: [AtomicU64; Kind::ALL.len()] = [const { AtomicU64::new(0) }; Kind::ALL.len()];

/// How many events of each kind this process has logged since it started.
pub fn counts() -> Vec<(&'static str, u64)> {
    Kind::ALL
        .iter()
        .map(|k| (k.name(), COUNTS[k.index()].load(Ordering::Relaxed)))
        .collect()
}

/// Log and count a connection that was closed because the headers of its request did not arrive in time. There is no request and no
/// answer, so the event names only the address of the connection: behind a proxy, that of the proxy.
pub fn headers_too_slow(client: IpAddr) {
    let kind = Kind::SlowClient;
    COUNTS[kind.index()].fetch_add(1, Ordering::Relaxed);
    let (name, client) = (kind.name(), client.to_canonical());
    tracing::warn!(
        target: "headla::security",
        event = name,
        "event={name} client={client} reason=\"the headers did not arrive in time\""
    );
}

/// Who a request turned out to be, filled in by the extractor that authenticates it, so the event
/// of an answer can name the actor.
#[derive(Debug, Clone, Default)]
pub struct Actor(Arc<Mutex<Option<String>>>);

impl Actor {
    pub fn set(&self, who: String) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = Some(who);
        }
    }

    pub(super) fn get(&self) -> Option<String> {
        self.0.lock().ok().and_then(|s| s.clone())
    }
}

/// The old keys that a request names and that were left as they were sent (issue #1429), each with the reason: the caller may not use what
/// it was renamed to. Kept with the request, for the log only.
#[derive(Debug, Clone)]
pub(super) struct Withheld(pub Vec<(String, String)>);

impl Withheld {
    /// Why the key that `problem` refuses as a missing one was withheld; None when it refuses something else. The error has the key whole,
    /// also when the answer cuts it (issue #1705).
    fn reason(self, problem: &Problem) -> Option<String> {
        let path = problem.source.as_ref()?.missing_key()?;
        let mut keys = self.0.into_iter();
        keys.find(|(key, _)| path.split('.').any(|word| word == key))
            .map(|(_, reason)| reason)
    }
}

/// The problem as the log has to tell it: when the key it refuses as a missing one was withheld, it is a failed authorization.
fn told(mut problem: Problem, withheld: Option<Withheld>) -> Problem {
    let known = unseen_reason(&problem).is_some();
    let withheld = withheld.filter(|_| !known);
    if let Some(reason) = withheld.and_then(|w| w.reason(&problem)) {
        problem.source = problem.source.map(|shown| headla_core::ApiError::Unseen {
            shown: Box::new(shown),
            reason,
            gone: false,
        });
    }
    problem
}

/// The event of a problem. A refusal whose answer does not say it is one (issue #1377) is still a failed authorization; a value that is
/// refused in a field the answer may not name (issue #1428) is the event of a refused value, and so is one that was saved for a field that is
/// there for nobody any more (issue #1524), whatever the answer says of it.
fn kind_of_problem(problem: &Problem) -> Option<Kind> {
    if problem.source.as_ref().is_some_and(|e| e.is_gone()) {
        return Some(Kind::InputValidationFail);
    }
    match (unseen_reason(problem), problem.code) {
        (Some(_), "VALIDATION_FAILED" | "UNKNOWN_REFERENCE") => Some(Kind::InputValidationFail),
        (Some(_), "DUPLICATE_VALUE") => Some(Kind::BusinessRuleFail),
        (Some(_), _) => Some(Kind::AuthzFail),
        (None, code) => kind_of(problem.status, code),
    }
}

/// Why the request was really refused, when its answer does not say it.
fn unseen_reason(problem: &Problem) -> Option<&str> {
    problem.source.as_ref().and_then(|e| e.unseen_reason())
}

/// How many fields a line names; a request can hold thousands of wrong ones.
const FIELDS_NAMED: usize = 20;

/// The names of the refused fields, with `…` in the place of those after the first [`FIELDS_NAMED`].
fn field_names(problem: &Problem) -> String {
    let errors = problem.errors.iter();
    let mut names: Vec<String> = errors.take(FIELDS_NAMED).map(|e| safe(&e.field)).collect();
    if problem.errors.len() > FIELDS_NAMED {
        names.push("…".into());
    }
    names.join(",")
}

/// What one event says: everything is text that is safe to write.
fn describe(kind: Kind, problem: &Problem, who: &str, parts: &[&str; 4]) -> String {
    let [request, client, method, path] = parts;
    let reason = unseen_reason(problem).map(|why| format!(" reason=\"{}\"", safe(why)));
    format!(
        "event={} request={} client={} actor={} method={} path={} status={} code={} fields=[{}]{}",
        kind.name(),
        safe(request),
        safe(client),
        safe(who),
        safe(method),
        safe(path),
        problem.status,
        problem.code,
        field_names(problem),
        reason.unwrap_or_default()
    )
}

/// The problem of an answer: the one it sends, or the one it keeps without showing it (`Unsent`).
fn problem_of(response: &Response) -> Option<&Problem> {
    let kept = response.extensions();
    kept.get::<Problem>()
        .or_else(|| kept.get::<Unsent>().map(|u| &u.0))
}

/// Log the event of an answer that is one, and count it.
pub async fn security_events(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let actor = Actor::default();
    req.extensions_mut().insert(actor.clone());
    let withheld = req.extensions_mut().remove::<Withheld>();
    let client = state
        .edge
        .client_address(req.headers(), req.extensions())
        .map_or_else(|| "-".to_string(), |ip| ip.to_string());
    let (method, path) = (req.method().to_string(), req.uri().path().to_string());
    let response = next.run(req).await;
    let problem = problem_of(&response).map(|p| told(p.clone(), withheld));
    let kind = problem.and_then(|p| kind_of_problem(&p).map(|k| (k, p)));
    if let Some((kind, problem)) = kind {
        COUNTS[kind.index()].fetch_add(1, Ordering::Relaxed);
        let request = response
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-")
            .to_string();
        let who = actor.get().unwrap_or_else(|| "-".to_string());
        let text = describe(kind, &problem, &who, &[&request, &client, &method, &path]);
        tracing::warn!(target: "headla::security", event = kind.name(), "{text}");
    }
    response
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
