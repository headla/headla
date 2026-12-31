//! The one API error response: every error is an RFC 9457 problem
//! (`application/problem+json`, see `problem.rs`) and never shows internal
//! details (those go to the log).

use crate::http::problem::{Problem, CONTENT_TYPE};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use headla_core::ApiError as CoreError;

/// An error answer. Wraps the core error so it can implement `IntoResponse`.
#[derive(Debug)]
pub struct ApiError(pub CoreError);

pub type ApiResult<T> = Result<T, ApiError>;

/// The inside story of a server error, kept on the response so the middleware
/// can log it together with the request's reference. It is never sent.
#[derive(Debug, Clone)]
pub struct Cause(pub String);

impl From<CoreError> for ApiError {
    fn from(e: CoreError) -> Self {
        ApiError(e)
    }
}

/// The challenge of a 401 answer (RFC 9110, section 15.5.2: a 401 MUST carry one). The API takes
/// `Authorization: Bearer`, so the scheme is `Bearer` (RFC 6750, section 3): a request that
/// presented a token that failed names `error="invalid_token"`; one that presented none, or
/// sent credentials to sign in, gets the bare challenge (the RFC says to give no error code then).
fn challenge(e: &CoreError) -> &'static str {
    match e {
        CoreError::TokenExpired => {
            "Bearer realm=\"headla\", error=\"invalid_token\", error_description=\"The access token expired\""
        }
        CoreError::InvalidToken => "Bearer realm=\"headla\", error=\"invalid_token\"",
        _ => "Bearer realm=\"headla\"",
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        self.with_members(serde_json::Map::new())
    }
}

impl ApiError {
    /// The error answer with further extension members beside the standard ones (RFC 9457, section 3.2).
    pub fn with_members(self, members: serde_json::Map<String, serde_json::Value>) -> Response {
        let mut problem = Problem::of(&self.0);
        problem.members = members;
        let status =
            StatusCode::from_u16(problem.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let body = problem.to_value(None).to_string();
        let mut response = (status, [(header::CONTENT_TYPE, CONTENT_TYPE)], body).into_response();
        if let Some(secs) = self.0.retry_after() {
            if let Ok(v) = HeaderValue::from_str(&secs.to_string()) {
                response.headers_mut().insert(header::RETRY_AFTER, v);
            }
        }
        let extra = match problem.status {
            401 => Some((header::WWW_AUTHENTICATE, challenge(&self.0))),
            // RFC 9110, section 15.5.16: say which media type would have been accepted.
            415 => Some((header::ACCEPT, "application/json")),
            _ => None,
        };
        if let Some((name, value)) = extra {
            response
                .headers_mut()
                .insert(name, HeaderValue::from_static(value));
        }
        if let CoreError::Internal(detail) = &self.0 {
            response.extensions_mut().insert(Cause(detail.clone()));
        }
        // The middleware adds the request path as `instance` from this.
        response.extensions_mut().insert(problem);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn errors_are_problem_json_with_their_status() {
        let r = ApiError(CoreError::forbidden()).into_response();
        assert_eq!(r.status(), StatusCode::FORBIDDEN);
        let r = ApiError(CoreError::internal("db at 10.0.0.1 exploded")).into_response();
        assert_eq!(r.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let content = r
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok());
        assert_eq!(content, Some("application/problem+json"));
        let bytes = to_bytes(r.into_body(), 4096).await.unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes).to_string();
        assert!(!text.contains("10.0.0.1"), "{text}");
        assert!(
            text.contains("\"type\":\"https://headla.com/problems/internal-error\""),
            "{text}"
        );
    }

    #[test]
    fn every_401_carries_a_bearer_challenge_and_only_a_failed_token_names_an_error() {
        let header_of = |e: CoreError| {
            let r = ApiError(e).into_response();
            assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
            r.headers()
                .get("www-authenticate")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string()
        };
        for e in [
            CoreError::InvalidCredentials,
            CoreError::OtpRequired,
            CoreError::InvalidOtp,
        ] {
            assert_eq!(header_of(e), "Bearer realm=\"headla\"");
        }
        assert_eq!(
            header_of(CoreError::InvalidToken),
            "Bearer realm=\"headla\", error=\"invalid_token\""
        );
        assert!(header_of(CoreError::TokenExpired)
            .contains("error_description=\"The access token expired\""));
        // No other status carries a challenge.
        let r = ApiError(CoreError::forbidden()).into_response();
        assert!(r.headers().get("www-authenticate").is_none());
    }

    #[test]
    fn a_415_names_the_media_type_it_accepts() {
        let r = ApiError(CoreError::UnsupportedMediaType("no".into())).into_response();
        assert_eq!(r.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        let accept = r.headers().get("accept").and_then(|v| v.to_str().ok());
        assert_eq!(accept, Some("application/json"));
    }

    #[test]
    fn a_rate_limit_answer_says_how_long_to_wait() {
        let r = ApiError(CoreError::TooManyAttempts(90)).into_response();
        assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
        let wait = r.headers().get("retry-after").and_then(|v| v.to_str().ok());
        assert_eq!(wait, Some("90"));
        // So does the answer of a server that is busy hashing passwords (issue #1492).
        let r = ApiError(CoreError::Busy(10)).into_response();
        assert_eq!(r.status(), StatusCode::SERVICE_UNAVAILABLE);
        let wait = r.headers().get("retry-after").and_then(|v| v.to_str().ok());
        assert_eq!(wait, Some("10"));
    }
}
