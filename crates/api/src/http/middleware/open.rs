//! The open requests of one client address (issue #1859; OWASP ASVS 5.0.0 V15.2.2). A request is open from its headers to the last byte of its
//! answer, so a client that reads slowly holds its slot, and one that went away gives it back.

use super::{alias, limit_pauses, UNCOUNTED};
use crate::http::extract::Reading;
use crate::http::state::AppState;
use axum::body::Body;
use axum::extract::Request;
use axum::response::Response;
use axum::Router;
use headla_core::{address_key, ApiError as CoreError};
use headla_services::Slot;
use http_body_util::BodyExt;
use tower::ServiceExt;

/// Let a request in: with a slot for its address, a limit on how it sends its body, and room for that body. One without a slot is
/// refused by the layer [`super::refuse_unread`], inside the rate limit, so it counts like any other; nothing of its body is read. The liveness ping needs
/// no slot, as it needs none in the rate limit: a probe is never locked out.
pub async fn admit(state: AppState, inner: Router, mut req: Request) -> Response {
    let ip = state
        .edge
        .client_address(req.headers(), req.extensions())
        .map(|ip| ip.to_string());
    let address = address_key(ip.as_deref());
    let slot = state.edge.holds.requests.take(&address);
    // This copy keeps the room for the body until the answer is there, also when the handler has dropped the request.
    let reading = Reading::of(&state.edge, address, req.body());
    req.extensions_mut().insert(reading.clone());
    let mut req = limit_pauses(req, state.edge.read_limits.body_pause);
    let response = if slot.is_none() && req.uri().path() != UNCOUNTED {
        alias::refuse(&mut req, CoreError::TooManyOpenRequests);
        match inner.oneshot(req).await {
            Ok(r) => r,
            Err(never) => match never {},
        }
    } else {
        alias::dispatch(state, inner, req).await
    };
    drop(reading);
    match slot {
        Some(slot) => holding(response, slot),
        None => response,
    }
}

/// The answer, which holds the slot while its body is there. The connection gets a copy in the extensions, because the HTTP library drops a
/// short body long before the client has all of it.
fn holding(mut response: Response, slot: Slot) -> Response {
    response.extensions_mut().insert(slot.clone());
    // `map_err` keeps the length of the body; the errors stay as they are.
    response.map(|body| {
        Body::new(body.map_err(move |e| {
            let _held = &slot;
            e
        }))
    })
}
