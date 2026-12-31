//! Old keys that still work (issue #2). After a collection or a field is renamed with an alias, a request that names the old key is
//! read as if it named the new one (the path, `fields`, `sort` and `filter` of the query, the keys of a write), and the answer carries
//! `Deprecation: @<unix time>` (the rename, RFC 9745) and `Sunset` (the end of the period) so a client finds out. The permissions are those of the new key: an old key of
//! something the caller may not use stays as it was sent, so it answers as a key that does not exist (issue #1429). An
//! answer that refuses (status 400 and up) says nothing about the old key. The request is read before the router sees it, because
//! the path decides which route answers. Each such request is counted for the rate limit before the old keys are read, because that costs
//! queries when Redis is away (issue #1864), and so before its body is read (issue #1647). The caller of a write whose body is read here is
//! looked up before that, who decides how large it may be (issue #1859); any other caller only when the request names an old key or the old
//! keys could not be read (issue #1631). The layers that do both for every other request come later; what is found here is kept with the
//! request.

use super::events::Withheld;
use super::{limit, Stalled, MAX_ADDRESS_BYTES};
use crate::http::deprecated::deprecation_value;
use crate::http::error::ApiError;
use crate::http::extract::{is_json, known_caller, name_actor, pairs, whole, NotRead};
use crate::http::state::AppState;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{header, request::Parts, HeaderValue, Method, Uri};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Router;
use headla_core::items::json_body;
use headla_core::model::aliases::{self, deprecated_since, http_date, sunset, Translated};
use headla_core::{ApiError as CoreError, Caller};
use headla_services::{OldKeys, OldKeysRead};
use http_body_util::{BodyExt, Full};
use serde_json::Value;
use std::future::ready;
use std::time::Instant;
use tower::ServiceExt;

/// The routes whose paths name a collection.
fn names_a_collection(path: &str) -> bool {
    ["/items/", "/collections/", "/fields/"]
        .iter()
        .any(|p| path.starts_with(p))
}

/// The request with the URI and the body of `t`.
fn rebuilt(mut req: Request, t: &Translated, body: Option<Vec<u8>>) -> Request {
    let query = t.query.as_ref().map(|q| {
        form_urlencoded::Serializer::new(String::new())
            .extend_pairs(q)
            .finish()
    });
    let uri = match query.filter(|q| !q.is_empty()) {
        Some(q) => format!("{}?{q}", t.path),
        None => t.path.clone(),
    };
    if let Ok(uri) = uri.parse::<Uri>() {
        *req.uri_mut() = uri;
    }
    if let Some(bytes) = body {
        req.headers_mut()
            .insert(header::CONTENT_LENGTH, HeaderValue::from(bytes.len()));
        *req.body_mut() = Body::from(bytes);
    }
    req
}

/// The caller whose old keys may be read: nobody when the token of the request is refused or its person still has to set up two-factor
/// sign-in. The router refuses such a request, with the keys as they were sent.
async fn reader(state: &AppState, parts: &mut Parts) -> Option<Caller> {
    let caller = known_caller(parts, state).await?;
    (!caller.two_factor_pending).then_some(caller)
}

/// A body whose reading fails with `error`, as the one that was read before it.
fn broken(error: axum::Error) -> Body {
    let nothing = Full::new(Bytes::new()).map_err(|never| match never {});
    Body::new(nothing.with_trailers(ready(Some(Err(error)))))
}

/// Is this a JSON write of items? Only the body of such a request may name an old key.
fn writes_items(parts: &Parts) -> bool {
    let kind = parts.headers.get(header::CONTENT_TYPE);
    matches!(parts.method.as_str(), "POST" | "PATCH" | "PUT")
        && parts.uri.path().starts_with("/items/")
        && is_json(kind.and_then(|v| v.to_str().ok()))
}

/// The JSON body of a write of items, None for a body the route refuses (no JSON, or a key twice in one object, issue #1608), which is
/// given on as it was sent; and the body to send on. A body that is refused, as one that is too large, marks the request as [`Unread`]
/// (issue #1591); one that broke off breaks off again for the route, which answers it as it always does.
async fn written(parts: &mut Parts, caller: Caller, body: Body) -> (Option<Value>, Body) {
    match whole(&parts.extensions, body).await {
        Ok(all) => (json_body(&all).ok(), Body::from(all)),
        Err(NotRead::Refused(why)) => {
            parts.extensions.insert(Unread(why, Some(caller)));
            (None, Body::empty())
        }
        Err(NotRead::Broken(e)) => (None, broken(e)),
    }
}

/// The request `sent` as `caller` reads it. A `PATCH` that makes the one item of a single-item collection is read as the `POST` it amounts to,
/// so that an old key works for the right the write really needs (issue #1460). Which of the two it is costs a query, made only for a caller
/// who may use the old key in one of them: nobody else learns from a failure of it that the key means something.
async fn read_by(
    state: &AppState,
    old: &OldKeys,
    sent: aliases::Parts<'_>,
    caller: &Caller,
) -> Result<OldKeysRead, CoreError> {
    let changes = old.read(sent, caller);
    let Some(coll) = old.single(sent) else {
        return Ok(changes);
    };
    let (_, path, query, body) = sent;
    let makes = old.read(("POST", path, query, body), caller);
    if changes.now.is_none() && makes.now.is_none() {
        return Ok(changes);
    }
    let made = state.services.items.makes_single(&coll).await?;
    Ok(if made { makes } else { changes })
}

/// Kept in the extensions of a request that goes no further: why (its address is too long, issue #1861, or has too many requests open, issue
/// #1859, its body was refused and is gone, issue #1591, or the database did not answer for the old keys), and who sent it, unless nobody has
/// looked that up.
#[derive(Debug, Clone)]
struct Unread(CoreError, Option<Caller>);

/// Mark the request as one that is refused before anybody asks who sent it.
pub(super) fn refuse(req: &mut Request, why: CoreError) {
    req.extensions_mut().insert(Unread(why, None));
}

/// Answer a request that could not be read with the reason, which a client may act on (a `503` says to try again), and not as one whose
/// key does not exist. The layer lies inside the rate limit, so such a request is counted for its caller like any other, and inside the layers
/// that give every answer its headers. No extractor of a route has run, so the security event is told here who the caller is (issue #1631).
pub async fn refuse_unread(mut req: Request, next: Next) -> Response {
    match req.extensions_mut().remove::<Unread>() {
        Some(Unread(why, caller)) => {
            if let Some(caller) = &caller {
                name_actor(req.extensions(), caller);
            }
            ApiError(why).into_response()
        }
        None => next.run(req).await,
    }
}

/// The old keys that still work. A read that fails is made once more, so that a short failure does not end a request, which most often names
/// no old key at all (issue #1678). One that took too long is not: it has used up the time a request gets (issue #1491), or it waited a second
/// or more, as for a free connection when all are busy, and would wait again. The first
/// error goes to the log, because a request that then works tells nobody of it.
async fn old_keys(state: &AppState) -> Result<Option<OldKeys>, CoreError> {
    let schema = &state.services.schema;
    let began = Instant::now();
    match schema.old_keys().await {
        Err(why) if why != CoreError::TookTooLong && began.elapsed().as_secs() == 0 => {
            tracing::warn!(error = %why, "the old keys could not be read; they are read once more");
            schema.old_keys().await
        }
        read => read,
    }
}

/// The request when the old keys themselves could not be read: every caller the router would let in gets the reason, one who is not signed in
/// too, whichever key the request names. What the caller may use comes from the same read, so an error for some keys only would tell which of them means something
/// (issue #1631).
async fn unread(state: &AppState, req: Request, why: CoreError) -> Request {
    let (mut parts, body) = req.into_parts();
    if let Some(caller) = reader(state, &mut parts).await {
        parts.extensions.insert(Unread(why, Some(caller)));
    }
    Request::from_parts(parts, body)
}

/// Read the request through the old keys: the request to give the router, and what was found.
async fn read(state: &AppState, old: &OldKeys, req: Request) -> (Request, Option<Translated>) {
    let (mut parts, body) = req.into_parts();
    let (value, body) = if writes_items(&parts) {
        let Some(caller) = reader(state, &mut parts).await else {
            // The router refuses the request, whose body nobody has read (issue #1647). How much would be read depends on the caller.
            return (Request::from_parts(parts, body), None);
        };
        written(&mut parts, caller, body).await
    } else {
        (None, body)
    };
    if Stalled::is_in(&parts.extensions) || parts.extensions.get::<Unread>().is_some() {
        // `refuse_slow_body` or `refuse_unread` answers it, with the headers every answer has.
        return (Request::from_parts(parts, body), None);
    }
    let (path, query) = (parts.uri.path().to_string(), parts.uri.query().map(pairs));
    let method = parts.method.to_string();
    let named = (
        method.as_str(),
        path.as_str(),
        query.as_deref(),
        value.as_ref(),
    );
    if !old.named(named) {
        return (Request::from_parts(parts, body), None);
    }
    let Some(caller) = reader(state, &mut parts).await else {
        // The router refuses the request before it looks at any key.
        return (Request::from_parts(parts, body), None);
    };
    let found = match read_by(state, old, named, &caller).await {
        Ok(found) => found,
        Err(why) => {
            parts.extensions.insert(Unread(why, Some(caller)));
            return (Request::from_parts(parts, body), None);
        }
    };
    parts.extensions.insert(Withheld(found.withheld));
    let req = Request::from_parts(parts, body);
    match found.now {
        Some(t) => {
            let new_body = t.body.as_ref().and_then(|v| serde_json::to_vec(v).ok());
            (rebuilt(req, &t, new_body), Some(t))
        }
        None => (req, None),
    }
}

/// Count the request for the rate limit: is it within the limit? The layer of the router refuses one that is not.
async fn within_limit(state: &AppState, req: Request) -> (Request, bool) {
    let (mut parts, body) = req.into_parts();
    let within = limit::count(state, &mut parts).await.is_ok();
    (Request::from_parts(parts, body), within)
}

/// Is the address longer than a request may have?
fn too_long(uri: &Uri) -> bool {
    let address = uri.path_and_query().map_or("", |a| a.as_str());
    address.len() > MAX_ADDRESS_BYTES
}

/// Give every request to `inner`, after it is read through the old keys that still work. A preflight (`OPTIONS`) has no caller, so it is
/// given on as it was sent, and so is a request over the rate limit, for which nothing is read.
pub async fn dispatch(state: AppState, inner: Router, req: Request) -> Response {
    let mut notice = None;
    let mut req = req;
    if too_long(req.uri()) {
        refuse(&mut req, CoreError::AddressTooLong);
    } else if names_a_collection(req.uri().path()) && req.method() != Method::OPTIONS {
        let (counted, within) = within_limit(&state, req).await;
        req = counted;
        if within {
            match old_keys(&state).await {
                Ok(Some(old)) => {
                    let (read, found) = read(&state, &old, req).await;
                    req = read;
                    notice = found.map(|t| (deprecated_since(&t.used), sunset(&t.used)));
                }
                Ok(None) => {}
                Err(why) => req = unread(&state, req, why).await,
            }
        }
    }
    let mut response = match inner.oneshot(req).await {
        Ok(r) => r,
        Err(never) => match never {},
    };
    if let Some((Some(since), Some(end))) = notice.filter(|_| response.status().as_u16() < 400) {
        let headers = response.headers_mut();
        if let Ok(v) = HeaderValue::from_str(&deprecation_value(since)) {
            headers.insert("deprecation", v);
        }
        if let Ok(v) = HeaderValue::from_str(&http_date(end)) {
            headers.insert("sunset", v);
        }
    }
    response
}

#[cfg(test)]
#[path = "alias_tests.rs"]
mod tests;
