//! The routes that are deprecated, in one table next to the OpenAPI annotations (issue #272, policy in `docs/upgrades.md`).
//!
//! A row is announced in two places from this one table, so they cannot disagree: the middleware
//! (`middleware::deprecation`) adds `Deprecation: @<unix time>` (RFC 9745) and `Sunset: <HTTP date>` (RFC 8594) to every
//! answer of the route, and the OpenAPI document marks the operation `deprecated` and describes both headers on its answers.

use axum::http::Method;
use headla_core::model::aliases::http_date;
use utoipa::openapi::header::Header;
use utoipa::openapi::path::{Operation, PathItem};
use utoipa::openapi::{Deprecated, OpenApi, RefOr};

/// One deprecated route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deprecation {
    /// The method in capitals, as the OpenAPI document has it (`GET`).
    pub method: &'static str,
    /// The path as the OpenAPI document writes it (`/items/{collection}`).
    pub path: &'static str,
    /// When it was deprecated, in seconds since 1970 (UTC).
    pub since: i64,
    /// When it may go away, in seconds since 1970 (UTC).
    pub sunset: i64,
}

/// Every deprecated route. A route is added here in the release that announces its removal (see `docs/upgrades.md`).
pub const DEPRECATED: &[Deprecation] = &[];

/// The value of `Deprecation`: a structured-field date, `@` and the seconds since 1970 (RFC 9745). The deprecated routes and the
/// old keys of a rename (`middleware::alias`) both write it here, so the API has one form.
pub fn deprecation_value(since: i64) -> String {
    format!("@{since}")
}

impl Deprecation {
    /// The value of `Deprecation` of this row.
    pub fn deprecation_value(&self) -> String {
        deprecation_value(self.since)
    }

    /// The value of `Sunset`: an HTTP date (RFC 8594), written by the same helper as the `Sunset` of an old key.
    pub fn sunset_value(&self) -> String {
        http_date(self.sunset)
    }

    /// Does this row cover a request? Only the route itself: `route` is the pattern the router matched (axum's
    /// `MatchedPath`, `/users/{id}`), never the raw path, so a fixed route beside it (`/users/me`) stays apart.
    /// `HEAD` is answered by the `GET` route, so it is covered by a `GET` row.
    fn covers(&self, method: &Method, route: &str) -> bool {
        let same =
            method.as_str() == self.method || (*method == Method::HEAD && self.method == "GET");
        same && route == self.path
    }
}

/// The row of `table` that covers a request with `method` on the matched route pattern `route`.
pub fn find<'a>(table: &'a [Deprecation], method: &Method, route: &str) -> Option<&'a Deprecation> {
    table.iter().find(|row| row.covers(method, route))
}

/// The operation of a path item for a method in capitals.
fn operation<'a>(item: &'a mut PathItem, method: &str) -> Option<&'a mut Operation> {
    match method {
        "GET" => item.get.as_mut(),
        "POST" => item.post.as_mut(),
        "PUT" => item.put.as_mut(),
        "PATCH" => item.patch.as_mut(),
        "DELETE" => item.delete.as_mut(),
        _ => None,
    }
}

/// A header of type string with a description and an example value.
fn header(description: &str, example: String) -> RefOr<Header> {
    let mut h = Header::default();
    h.description = Some(description.to_string());
    h.example = Some(example.into());
    RefOr::T(h)
}

/// Mark every row of `table` in the document: the operation is `deprecated`, and every answer describes both headers.
pub fn describe(doc: &mut OpenApi, table: &[Deprecation]) {
    for row in table {
        let item = doc.paths.paths.get_mut(row.path);
        let Some(op) = item.and_then(|i| operation(i, row.method)) else {
            continue;
        };
        op.deprecated = Some(Deprecated::True);
        for answer in op.responses.responses.values_mut() {
            let RefOr::T(answer) = answer else { continue };
            let since = "When the route was deprecated (RFC 9745).";
            let sunset = "When the route may be removed (RFC 8594).";
            answer
                .headers
                .insert("Deprecation".into(), header(since, row.deprecation_value()));
            answer
                .headers
                .insert("Sunset".into(), header(sunset, row.sunset_value()));
        }
    }
}

/// The document's hook: marks the rows of [`DEPRECATED`].
#[derive(Debug)]
pub struct Describe;

impl utoipa::Modify for Describe {
    fn modify(&self, doc: &mut OpenApi) {
        describe(doc, DEPRECATED);
    }
}

#[cfg(test)]
#[path = "deprecated_tests.rs"]
mod tests;
