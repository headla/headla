//! The answer that carries the bytes of a file, and the parts of a request that ask for them: the headers that keep a browser from running what
//! it is sent, the `ETag` that lets it ask again cheaply, a part of the bytes on request (issue #289), and the download switch.

use super::range::{wanted, Wanted};
use crate::http::error::ApiError;
use axum::body::Body;
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use headla_core::files::{self, name};
use headla_core::ApiError as CoreError;
use headla_services::files::Served;

/// What a file may do in a browser: nothing loads, nothing runs, nothing frames it (a picture is drawn, a document is saved).
const CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

/// The same for video and audio (issue #964): the page a browser makes to play one loads the file again as media, from this address only.
const MEDIA_CSP: &str = "default-src 'none'; media-src 'self'; style-src 'unsafe-inline'; sandbox";

/// The header of the transform: `applied`, or `unsupported` when the picture is sent as it is.
pub const TRANSFORM_HEADER: &str = "x-headla-transform";

/// Kept in the extensions of an answer that has no time as a whole (`http::edge::ANSWER_LIMIT`): a download goes on for as long as it moves.
#[derive(Debug, Clone)]
pub struct Unhurried;

/// The tags of the bytes the request has (`If-None-Match`).
fn tags(headers: &HeaderMap) -> impl Iterator<Item = &str> {
    let sent = headers.get(header::IF_NONE_MATCH);
    let sent = sent.and_then(|v| v.to_str().ok()).unwrap_or_default();
    sent.split(',').map(str::trim)
}

/// Does `If-None-Match` name this tag? Only bytes that were sent once have a tag to name, so they need not be made to know that they can be
/// (issue #1579); `*` names none and says nothing about them.
pub fn names(headers: &HeaderMap, etag: &str) -> bool {
    let plain = |t: &str| t.trim_start_matches("W/").to_string();
    tags(headers).any(|t| plain(t) == plain(etag))
}

/// Does the request already have these bytes, which can be sent (`If-None-Match` names their `ETag`, or is `*`)?
fn has(headers: &HeaderMap, etag: &str) -> bool {
    names(headers, etag) || tags(headers).any(|t| t == "*")
}

fn set(response: &mut Response, name: HeaderName, value: &str) {
    if let Ok(v) = HeaderValue::from_str(value) {
        response.headers_mut().insert(name, v);
    }
}

/// The answer for a file: its bytes, a part of them (`206`, issue #289), `416` for a part outside them, or `304` when the request has them already.
pub fn file_response(served: Served, request: &HeaderMap) -> Response {
    let mut response = Response::new(Body::empty());
    guarded(&mut response, &served);
    let size = served.content.size();
    if has(request, &served.etag) {
        *response.status_mut() = StatusCode::NOT_MODIFIED;
        return response;
    }
    match wanted(request, size, &served.etag) {
        Wanted::Whole => bytes(&mut response, served, 0, size),
        Wanted::Part { start, len } => {
            *response.status_mut() = StatusCode::PARTIAL_CONTENT;
            let last = start + len - 1;
            set(
                &mut response,
                header::CONTENT_RANGE,
                &format!("bytes {start}-{last}/{size}"),
            );
            bytes(&mut response, served, start, len);
        }
        Wanted::Unsatisfiable => {
            let why = format!(
                "The range is outside the file of {size} bytes, or asks for more than one part."
            );
            response = ApiError(CoreError::UnservableRange(why)).into_response();
            guarded(&mut response, &served);
            set(
                &mut response,
                header::CONTENT_RANGE,
                &format!("bytes */{size}"),
            );
        }
    }
    response
}

/// `len` bytes of the file from `start` on, read a chunk at a time while they are sent, with what they are and how a browser may use them.
fn bytes(response: &mut Response, served: Served, start: u64, len: u64) {
    set(response, header::CONTENT_LENGTH, &len.to_string());
    set(response, header::CONTENT_TYPE, &served.content_type);
    let disposition = name::disposition(served.inline, &served.filename);
    set(response, header::CONTENT_DISPOSITION, &disposition);
    response.extensions_mut().insert(Unhurried);
    *response.body_mut() = Body::from_stream(served.content.read(start, len));
}

/// The headers of every answer for a file, whatever is sent of it.
fn guarded(response: &mut Response, served: &Served) {
    set(response, header::ETAG, &served.etag);
    // Private, and asked again each time: who may read a file is decided at each request.
    set(response, header::CACHE_CONTROL, "private, no-cache");
    // `format=auto` answers WebP only to a browser that accepts it (issue #287).
    set(response, header::VARY, "Authorization, Accept");
    set(response, header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    let media = files::media::plays(&served.content_type);
    set(
        response,
        header::CONTENT_SECURITY_POLICY,
        if media { MEDIA_CSP } else { CSP },
    );
    set(response, header::ACCEPT_RANGES, "bytes");
    if let Some(done) = served.transform {
        set(response, HeaderName::from_static(TRANSFORM_HEADER), done);
    }
}

/// The request's `Accept` headers as one list, which `format=auto` reads (issue #287).
pub fn accept(request: &HeaderMap) -> String {
    let all: Vec<&str> = request
        .get_all(header::ACCEPT)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect();
    all.join(",")
}

/// Is `download` in the query and not switched off (`download`, `download=true`, `download=1`)?
pub fn wants_download(pairs: &[(String, String)]) -> bool {
    pairs
        .iter()
        .any(|(k, v)| k == "download" && !matches!(v.as_str(), "false" | "0"))
}

#[cfg(test)]
#[path = "send_tests.rs"]
mod tests;
