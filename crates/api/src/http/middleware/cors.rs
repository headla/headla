//! Which pages may read an answer in a browser (CORS, <https://fetch.spec.whatwg.org/#http-cors-protocol>; OWASP ASVS
//! 5.0.0 V3.4.2). Every website by default, or only those of `HEADLA_ALLOWED_ORIGINS` ([`AllowedOrigins`]).
//!
//! `Access-Control-Allow-Credentials` is never sent, so a browser never gives a page of another website an answer to a
//! request with the cookie. The admin comes from the server's own origin, where a browser asks for none of these headers.
//! The first set-up is for that origin alone: no website gets a permission for it, whatever the setting ([`own_pages_only`]).

use axum::extract::Request;
use axum::http::{header, Method};
use axum::middleware::Next;
use axum::response::Response;
use headla_core::AllowedOrigins;
use tower_http::cors::{AllowOrigin, CorsLayer};

/// The layer that answers preflight requests and names the website that may read an answer. With a list, every answer
/// says that it depends on `Origin`, so a cache never gives the answer for one website to another.
pub(super) fn cors(origins: &AllowedOrigins) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(allowed(origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
}

/// `*` for every website; with a list, the origin of the request when the list has it, else no header.
fn allowed(origins: &AllowedOrigins) -> AllowOrigin {
    match origins {
        AllowedOrigins::Every => AllowOrigin::any(),
        AllowedOrigins::Listed(list) => {
            let list = list.clone();
            AllowOrigin::predicate(move |origin, _| {
                list.iter()
                    .any(|listed| listed.as_bytes() == origin.as_bytes())
            })
        }
    }
}

/// The route that only Headla's own pages and programs may call: whoever sends it first is the administrator (issue #1862).
const OWN_PAGES: &str = "/setup";

/// Around [`cors`]: takes every CORS header off the answers of the set-up, so a browser sends no request of another website there after its
/// preflight, and shows it no answer.
pub(super) async fn own_pages_only(req: Request, next: Next) -> Response {
    let ours = req.uri().path() == OWN_PAGES;
    let mut response = next.run(req).await;
    if ours {
        for name in [
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            header::ACCESS_CONTROL_ALLOW_METHODS,
            header::ACCESS_CONTROL_ALLOW_HEADERS,
        ] {
            response.headers_mut().remove(name);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    // Closest tests: those of `headers.rs`, which run `api_layers` for every website and read the headers of one answer. A list of
    // websites needs a layer of its own for each value and reads a preflight too. The whole server is in `server/tests/allowed_origins.rs`.
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use axum::routing::get;
    use axum::Router;
    use tower::ServiceExt;

    /// The header `name` of the answer to `method` for a page of `origin`, when `HEADLA_ALLOWED_ORIGINS` is `value`.
    async fn header_of(value: &str, method: &str, origin: &str, name: &str) -> Option<String> {
        let origins = AllowedOrigins::parse(value).unwrap();
        let app = Router::<()>::new()
            .route("/x", get(|| async { "x" }))
            .layer(cors(&origins));
        let req = Request::builder().method(method).uri("/x");
        let req = req.header("origin", origin).body(Body::empty()).unwrap();
        let answer = app.oneshot(req).await.unwrap();
        assert_eq!(answer.status(), 200, "{value} {method} {origin}");
        let credentials = header::ACCESS_CONTROL_ALLOW_CREDENTIALS;
        assert!(!answer.headers().contains_key(credentials), "{value}");
        let found = answer.headers().get(name)?;
        found.to_str().ok().map(String::from)
    }

    #[tokio::test]
    async fn a_listed_website_gets_its_name_another_one_gets_none_and_no_list_is_every_website() {
        let (a, b) = ("https://a.example.com", "https://b.example.com");
        let both = format!("{a},{b}");
        for (value, origin, name) in [
            ("", a, Some("*")),
            (a, a, Some(a)),
            (a, b, None),
            (&both, b, Some(b)),
            ("none", a, None),
        ] {
            for method in ["GET", "OPTIONS"] {
                let got = header_of(value, method, origin, "access-control-allow-origin").await;
                assert_eq!(got.as_deref(), name, "{value} {method} {origin}");
                let vary = header_of(value, method, origin, "vary").await;
                let depends = (!value.is_empty()).then_some("origin");
                assert_eq!(vary.as_deref(), depends, "{value} {method} {origin}");
            }
        }
    }

    #[tokio::test]
    async fn a_preflight_names_the_methods_and_headers_a_page_may_use() {
        let a = "https://a.example.com";
        let methods = header_of(a, "OPTIONS", a, "access-control-allow-methods").await;
        assert_eq!(methods.as_deref(), Some("GET,POST,PATCH,DELETE,OPTIONS"));
        let headers = header_of(a, "OPTIONS", a, "access-control-allow-headers").await;
        assert_eq!(headers.as_deref(), Some("authorization,content-type"));
    }
}
