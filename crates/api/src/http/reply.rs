//! Successful answers: `{"data": …}`, `{"data", "count"}`, 204, or a raw body.

use crate::http::problem::{Problem, Unsent};
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

/// A JSON response with the content type every Headla answer uses.
pub fn json_response(status: StatusCode, body: &Value) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body.to_string(),
    )
        .into_response()
}

pub enum Reply {
    /// `{"data": …}`
    Data(Value),
    /// `{"data": …, "count": {"all": n, "matching": m}}`; `count` is left out when no count was asked for.
    WithCount(Value, Value),
    /// 204 without a body.
    NoContent,
    /// Any status with a body as is.
    Raw(StatusCode, Value),
    /// A browser sent on (303) to a path of this server, with no body.
    Redirect(String),
    /// The same for a request that was refused: the problem is not sent, only kept for its security event.
    Refused(String, Box<Problem>),
    /// Another reply with these headers added (a cookie, `Cache-Control`).
    Headers(Box<Reply>, Vec<(&'static str, String)>),
}

impl std::fmt::Debug for Reply {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reply").finish_non_exhaustive()
    }
}

impl Reply {
    pub fn data(v: impl Into<Value>) -> Reply {
        Reply::Data(v.into())
    }

    /// `{"data": …}` with a shape of `headla-wire` that the handler built (#829), so the answer is the described shape.
    pub fn shape(shape: &impl serde::Serialize) -> Reply {
        Reply::Data(serde_json::to_value(shape).unwrap_or(Value::Null))
    }

    /// This reply with these headers added.
    pub fn with(self, headers: Vec<(&'static str, String)>) -> Reply {
        Reply::Headers(Box::new(self), headers)
    }
}

impl IntoResponse for Reply {
    fn into_response(self) -> Response {
        match self {
            Reply::Data(d) => json_response(StatusCode::OK, &json!({ "data": d })),
            Reply::WithCount(d, count) => {
                let empty = count.as_object().map(|o| o.is_empty()).unwrap_or(true);
                let body = if empty {
                    json!({ "data": d })
                } else {
                    json!({ "data": d, "count": count })
                };
                json_response(StatusCode::OK, &body)
            }
            Reply::NoContent => StatusCode::NO_CONTENT.into_response(),
            Reply::Raw(status, body) => json_response(status, &body),
            Reply::Redirect(to) => {
                (StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response()
            }
            Reply::Refused(to, problem) => {
                let mut response = Reply::Redirect(to).into_response();
                response.extensions_mut().insert(Unsent(*problem));
                response
            }
            Reply::Headers(inner, headers) => {
                let mut response = inner.into_response();
                for (name, value) in headers {
                    if let Ok(v) = HeaderValue::from_str(&value) {
                        response
                            .headers_mut()
                            .append(HeaderName::from_static(name), v);
                    }
                }
                response
            }
        }
    }
}
