//! The answer of the fake S3 store with an object or a part of it.

use super::error;
use axum::body::Body;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

/// `answer` with a body whose length nobody knows before its end, so the server sends it in chunks and no `Content-Length`.
pub(super) fn without_length(answer: Response) -> Response {
    answer.map(|body| Body::from_stream(body.into_data_stream()))
}

/// The object, or the part one `Range: bytes=a-b` asks for (206, cut at the end; 416 when it starts past the end), as S3 answers.
pub(super) fn object(bytes: &[u8], range: Option<&str>, from_start: bool) -> Response {
    let Some(range) = range else {
        return (StatusCode::OK, bytes.to_vec()).into_response();
    };
    let parsed = range
        .strip_prefix("bytes=")
        .and_then(|r| r.split_once('-'))
        .and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?)));
    let Some((first, last)) = parsed.filter(|(a, b)| a <= b) else {
        return error(StatusCode::BAD_REQUEST, "InvalidArgument");
    };
    let size = bytes.len() as u64;
    if first >= size {
        return error(StatusCode::RANGE_NOT_SATISFIABLE, "InvalidRange");
    }
    let first_byte = if from_start { 0 } else { first };
    let last = (first_byte + (last - first)).min(size - 1);
    let first = first_byte;
    let part = bytes[first as usize..=last as usize].to_vec();
    let content_range = format!("bytes {first}-{last}/{size}");
    (
        StatusCode::PARTIAL_CONTENT,
        [("content-range", content_range)],
        part,
    )
        .into_response()
}
