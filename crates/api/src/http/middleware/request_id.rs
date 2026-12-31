//! The id of a request (`x-request-id`). A client may give its own, to find the request again in its log and in Headla's. Headla stores it
//! with every entry of the activity list, with versions and in the log, so an id that has not the form of one is dropped before anything
//! reads it, and the request gets one of Headla's, as when there is none (issue #1860).

use axum::extract::Request;
use axum::http::HeaderName;

/// The header with the id, in the request and in its answer.
pub(super) const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// The request without the id it brought, unless that is one id of the right form ([`headla_core::is_request_id`]).
pub(super) async fn drop_unfit(mut req: Request) -> Request {
    let mut sent = req.headers().get_all(REQUEST_ID).iter();
    let fits = match (sent.next(), sent.next()) {
        (Some(one), None) => one.to_str().is_ok_and(headla_core::is_request_id),
        _ => false,
    };
    if !fits {
        req.headers_mut().remove(REQUEST_ID);
    }
    req
}

#[cfg(test)]
#[path = "request_id_tests.rs"]
mod tests;
