//! The listing of the fake S3 store.

use super::{error, Inner, BUCKET};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use headla_core::time::stamp::iso_of;
use std::collections::BTreeMap;

/// `ListObjectsV2`: the keys with the prefix after the continuation token, one page, as S3 writes them.
pub(super) fn list(inner: &Inner, query: &str) -> Response {
    let pairs: BTreeMap<String, String> = form_urlencoded::parse(query.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if pairs.get("list-type").map(String::as_str) != Some("2") {
        return error(StatusCode::BAD_REQUEST, "InvalidArgument");
    }
    let prefix = pairs.get("prefix").cloned().unwrap_or_default();
    let token = pairs.get("continuation-token").map_or("", String::as_str);
    let after = token.strip_prefix("after=").unwrap_or("");
    let matching: Vec<_> = inner
        .objects
        .iter()
        .filter(|(k, _)| (inner.any_prefix || k.starts_with(&prefix)) && k.as_str() > after)
        .collect();
    let page = &matching[..matching.len().min(inner.page)];
    let truncated = inner.circle > 0 || matching.len() > page.len();
    let mut xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>{BUCKET}</Name><Prefix>{prefix}</Prefix><KeyCount>{}</KeyCount><IsTruncated>{truncated}</IsTruncated>", page.len());
    if inner.circle > 0 {
        let at = token.strip_prefix("circle=").and_then(|n| n.parse().ok());
        let next = at.map_or(0, |n: usize| (n + 1) % inner.circle);
        xml.push_str(&format!(
            "<NextContinuationToken>circle={next}</NextContinuationToken>"
        ));
    } else if let (true, Some((last, _))) = (truncated, page.last()) {
        xml.push_str(&format!(
            "<NextContinuationToken>after={last}</NextContinuationToken>"
        ));
    }
    for (key, (bytes, at)) in page {
        let when = iso_of(*at).replace("+00:00", ".000Z");
        xml.push_str(&format!("<Contents><Key>{key}</Key><LastModified>{when}</LastModified><Size>{}</Size></Contents>", bytes.len()));
    }
    xml.push_str("</ListBucketResult>");
    (StatusCode::OK, [("content-type", "application/xml")], xml).into_response()
}
