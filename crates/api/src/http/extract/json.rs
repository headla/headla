//! `JsonBody<T>`: the request body as JSON. A body that is not declared as JSON
//! (`Content-Type: application/json` or `application/…+json`) is a 415
//! UNSUPPORTED_CONTENT_TYPE (OWASP REST Security Cheat Sheet, "Validate content types"; RFC 9110,
//! section 15.5.16); it also means a page of another site cannot send one with a plain HTML form
//! or a "simple" cross-origin request (OWASP CSRF Prevention Cheat Sheet, "Disallowing simple
//! content types"). A request without a body does not need a `Content-Type`; an empty body or bad
//! JSON is a 400 INVALID_BODY, and so is a key that stands twice in one object (issue #1608), whatever the route reads the body as.
//! A body that is larger than its sender may send is a 413 BODY_TOO_LARGE, whatever its type (issue #1647). [`whole`] reads it.

use super::whole::{whole, NotRead};
use crate::http::error::ApiError;
use axum::body::Bytes;
use axum::extract::{FromRequest, Request};
use axum::http::header::CONTENT_TYPE;
use headla_core::items::{json_body, shape_refusal};
use headla_core::ApiError as CoreError;
use serde::de::DeserializeOwned;

#[derive(Debug)]
pub struct JsonBody<T>(pub T);

/// Parse a body: blank means "no body". [`json_body`] reads and checks the whole text, and the `T` is made of what it has read. Only a
/// body of the wrong shape is read again, for a refusal that says at which line and column it is wrong.
pub fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, CoreError> {
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return Err(CoreError::invalid_payload("A JSON body is required."));
    }
    serde_json::from_value(json_body(bytes)?)
        .or_else(|_| serde_json::from_slice(bytes))
        .map_err(|e| {
            CoreError::invalid_payload(format!("Body is not valid JSON: {}", shape_refusal(&e)))
        })
}

/// Is this `Content-Type` JSON: `application/json` or `application/…+json` (RFC 6839), in any
/// case, with or without parameters such as `charset`?
pub fn is_json(content_type: Option<&str>) -> bool {
    let Some(value) = content_type else {
        return false;
    };
    let media = value.split(';').next().unwrap_or("").trim().to_lowercase();
    media == "application/json"
        || media
            .strip_prefix("application/")
            .is_some_and(|sub| sub.len() > "+json".len() && sub.ends_with("+json"))
}

/// What is said of a body that ends before its end.
const BROKE_OFF: &str = "The request body broke off before its end.";

/// The body of a request as bytes, after checking its type: a body that is not blank must be
/// declared as JSON.
async fn typed_body(req: Request) -> Result<Bytes, ApiError> {
    let declared = req
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let (parts, body) = req.into_parts();
    let bytes = whole(&parts.extensions, body).await.map_err(|e| match e {
        NotRead::Refused(why) => ApiError(why),
        NotRead::Broken(_) => ApiError(CoreError::invalid_payload(BROKE_OFF)),
    })?;
    let blank = bytes.iter().all(|b| b.is_ascii_whitespace());
    if !blank && !is_json(declared.as_deref()) {
        return Err(ApiError(CoreError::UnsupportedMediaType(
            "The request body must be application/json: send Content-Type: application/json."
                .into(),
        )));
    }
    Ok(bytes)
}

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for JsonBody<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, _: &S) -> Result<Self, Self::Rejection> {
        let bytes = typed_body(req).await?;
        parse(&bytes).map(JsonBody).map_err(ApiError)
    }
}

/// Like [`JsonBody`], but a request with no body at all gives `T::default()` (a `DELETE` that
/// may carry the proof of who is asking).
#[derive(Debug)]
pub struct OptionalJson<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned + Default> FromRequest<S> for OptionalJson<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, _: &S) -> Result<Self, Self::Rejection> {
        let bytes = typed_body(req).await?;
        if bytes.iter().all(|b| b.is_ascii_whitespace()) {
            return Ok(OptionalJson(T::default()));
        }
        parse(&bytes).map(OptionalJson).map_err(ApiError)
    }
}

#[cfg(test)]
#[path = "json_tests.rs"]
mod tests;
