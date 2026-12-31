//! The language of the reader of a request (issue #239): the admin sends the language a person works in as
//! `Accept-Language`, and the server writes its own words (problems, built-in names) in it, English when it has no
//! language of theirs. Several header lines count as one list (RFC 9110, section 5.3).

use super::address::header_lines;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use std::convert::Infallible;

/// The language a request's header asks for, among the server's languages.
pub fn language_of(headers: &HeaderMap) -> &'static str {
    headla_core::i18n::negotiate(&header_lines(headers, "accept-language").join(","))
}

/// The reader's language as a handler argument (never refuses a request).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lang(pub &'static str);

impl<S: Send + Sync> FromRequestParts<S> for Lang {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Lang(language_of(&parts.headers)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn every_line_of_the_header_counts_and_no_header_is_english() {
        let mut headers = HeaderMap::new();
        assert_eq!(language_of(&headers), "en");
        headers.append("accept-language", HeaderValue::from_static("fr"));
        headers.append("accept-language", HeaderValue::from_static("ar;q=0.5"));
        assert_eq!(language_of(&headers), "ar");
    }
}
