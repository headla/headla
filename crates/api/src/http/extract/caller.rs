//! `Auth`: the caller of a request, resolved once from the bearer token and the client
//! address. A token in the URL is never read: it would end up in logs, proxies, browser
//! history and `Referer` headers (OWASP REST Security Cheat Sheet, "Sensitive information in
//! HTTP requests"; OWASP ASVS 5.0.0 V14.2.1).

use crate::http::error::ApiError;
use crate::http::state::AppState;
use axum::extract::FromRequestParts;
use axum::http::{header, request::Parts, Extensions};
use headla_core::{Caller, CallerKind};
use headla_services::Origin;

/// The caller of a request. A person whose role requires two-factor sign-in and who has
/// not set it up yet is refused (`SECOND_FACTOR_SETUP_REQUIRED`); use [`SetupAuth`] for the
/// few endpoints they may still use.
#[derive(Debug)]
pub struct Auth(pub Caller);

/// Like [`Auth`], but also lets through a person who still has to set up two-factor
/// sign-in: their own profile and the two-factor setup.
#[derive(Debug)]
pub struct SetupAuth(pub Caller);

/// The caller of a public answer that tells some people more (`/server/info`): a refused token does not refuse the request, and the
/// handler answers as it answers everybody. The refusal is kept, so it can still be the security event it is. Any other error (the
/// database does not answer) is the answer of the request, as for [`Auth`]: nobody knows then who asks (issue #1449).
#[derive(Debug)]
pub struct MaybeAuth(pub Result<Caller, ApiError>);

/// `Authorization: Bearer <token>`.
pub fn bearer_token(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(|t| t.trim().to_string())
}

fn token(parts: &Parts) -> Option<String> {
    bearer_token(&parts.headers)
}

/// The client address, recorded in the activity log: the peer of the connection, or the client a
/// trusted reverse proxy reports.
pub fn client_ip(parts: &Parts, state: &AppState) -> Option<String> {
    let client = state.edge.client_address(&parts.headers, &parts.extensions);
    client.map(|ip| ip.to_string())
}

/// The request's reference (`x-request-id`, set by the middleware), recorded in the activity log.
pub fn request_id(parts: &Parts) -> Option<String> {
    parts
        .headers
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(String::from)
}

/// The client's `User-Agent`, as sent.
fn user_agent(parts: &Parts) -> Option<String> {
    parts
        .headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(String::from)
}

/// Who sent a request, or why its token is refused, kept in its extensions once worked out, so a later reader (the items query, a handler
/// after the old keys were read) does not read the token again.
#[derive(Clone)]
struct Resolved(Result<Caller, headla_core::ApiError>);

/// The caller of the request, or `None` when the token is refused; for a reader that needs the person only to fill in a default or to know
/// what they may name.
pub(crate) async fn known_caller(parts: &mut Parts, state: &AppState) -> Option<Caller> {
    caller_of(parts, state).await.ok()
}

/// The caller of the request with these extensions, once worked out; None before, and when the token is refused.
pub(super) fn known_in(extensions: &Extensions) -> Option<&Caller> {
    let Resolved(known) = extensions.get::<Resolved>()?;
    known.as_ref().ok()
}

/// The extensions of a request that `caller` sent.
#[cfg(test)]
pub(super) fn sent_by(caller: Caller) -> Extensions {
    let mut extensions = Extensions::new();
    extensions.insert(Resolved(Ok(caller)));
    extensions
}

/// Who sent the request; from here on it takes the database connections of its caller (issue #1861).
async fn resolved(parts: &mut Parts, state: &AppState) -> Result<Caller, headla_core::ApiError> {
    let found = match parts.extensions.get::<Resolved>() {
        Some(Resolved(known)) => known.clone(),
        None => {
            let (token, ip) = (token(parts), client_ip(parts, state));
            // Whoever sends a token waits behind no visitor while it is looked up.
            headla_services::caller_is(token.is_none());
            let auth = &state.services.auth;
            let found = auth.authenticate(token.as_deref(), ip).await;
            parts.extensions.insert(Resolved(found.clone()));
            found
        }
    };
    let signed_in = |c: &Caller| c.kind() != CallerKind::Anonymous;
    headla_services::caller_is(!found.as_ref().is_ok_and(signed_in));
    found
}

/// The caller, with what is known of the request by now: its reference is set after the old keys are read.
async fn caller_of(parts: &mut Parts, state: &AppState) -> Result<Caller, ApiError> {
    let mut caller = resolved(parts, state).await?;
    caller.request = request_id(parts);
    caller.agent = user_agent(parts);
    name_actor(&parts.extensions, &caller);
    Ok(caller)
}

/// Tell the security event of the request whose `extensions` these are who sent it.
pub(crate) fn name_actor(extensions: &Extensions, caller: &Caller) {
    if let Some(actor) = extensions.get::<crate::http::middleware::Actor>() {
        let who = caller
            .user
            .clone()
            .or_else(|| caller.token.as_ref().map(|t| format!("token:{t}")));
        actor.set(who.unwrap_or_else(|| "anonymous".into()));
    }
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let caller = caller_of(parts, state).await?;
        if caller.two_factor_pending {
            return Err(headla_core::ApiError::TwoFactorSetupRequired.into());
        }
        Ok(Auth(caller))
    }
}

impl FromRequestParts<AppState> for SetupAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(SetupAuth(caller_of(parts, state).await?))
    }
}

impl FromRequestParts<AppState> for MaybeAuth {
    /// Every error but a refusal, which is kept in the value.
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match caller_of(parts, state).await {
            Err(e) if !matches!(e.0.status(), 401 | 403) => Err(e),
            who => Ok(MaybeAuth(who)),
        }
    }
}

/// Where the request came from (client address and request reference), for
/// routes that need no identity but record who tried.
#[derive(Debug)]
pub struct ClientOrigin(pub Origin);

impl FromRequestParts<AppState> for ClientOrigin {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(ClientOrigin(Origin {
            ip: client_ip(parts, state),
            request: request_id(parts),
            user_agent: user_agent(parts),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;

    fn parts(uri: &str, auth: Option<&str>) -> Parts {
        let mut b = Request::builder().uri(uri);
        if let Some(a) = auth {
            b = b.header("Authorization", a);
        }
        b.body(())
            .map(|r| r.into_parts().0)
            .unwrap_or_else(|_| Request::new(()).into_parts().0)
    }

    #[test]
    fn the_token_is_read_from_the_bearer_header_only() {
        assert_eq!(
            token(&parts("/x", Some("Bearer abc "))).as_deref(),
            Some("abc")
        );
        assert_eq!(
            token(&parts("/x", Some("  bearer  xyz"))).as_deref(),
            Some("xyz")
        );
        assert_eq!(token(&parts("/x", Some("Basic zzz"))), None);
        assert_eq!(token(&parts("/x", None)), None);
    }

    #[test]
    fn a_token_in_the_url_is_not_read() {
        // OWASP REST Security Cheat Sheet and ASVS 5.0.0 V14.2.1: no token in the query string.
        for uri in [
            "/x?access_token=q%2B1",
            "/x?access_token=q",
            "/x?a=1&access_token=q",
            "/x?ACCESS_TOKEN=q",
        ] {
            assert_eq!(token(&parts(uri, None)), None, "{uri}");
            assert_eq!(token(&parts(uri, Some("Basic zzz"))), None, "{uri}");
        }
        assert_eq!(
            token(&parts("/x?access_token=q", Some("Bearer h"))).as_deref(),
            Some("h"),
            "the header is the only source"
        );
    }

    #[test]
    fn the_request_reference_comes_from_the_header() {
        let mut b = Request::builder().uri("/x");
        b = b.header("x-request-id", "req-42");
        let with = b
            .body(())
            .map(|r| r.into_parts().0)
            .unwrap_or_else(|_| Request::new(()).into_parts().0);
        assert_eq!(request_id(&with).as_deref(), Some("req-42"));
        assert_eq!(request_id(&parts("/x", None)), None);
    }

    // Closest test: `the_request_reference_comes_from_the_header` (same shape, other header); it
    // reads a different function, so it cannot be extended.
    #[test]
    fn the_user_agent_is_read_as_sent() {
        let with = Request::builder()
            .uri("/x")
            .header("user-agent", "Mozilla/5.0 (Test)")
            .body(())
            .map(|r| r.into_parts().0)
            .unwrap_or_else(|_| Request::new(()).into_parts().0);
        assert_eq!(user_agent(&with).as_deref(), Some("Mozilla/5.0 (Test)"));
        assert_eq!(user_agent(&parts("/x", None)), None);
    }
}
