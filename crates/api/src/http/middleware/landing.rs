//! The address of the server in a browser (issue #1374): `GET /` that asks for a page is sent on to the admin, also before the first-run
//! setup, so a person who opens the address lands on the page to sign in or to set the project up. A program gets the answer of the API.

use crate::http::extract::header_lines;
use crate::http::reply::Reply;
use axum::extract::Request;
use axum::http::{header, HeaderValue, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use headla_core::net::accept::weight_of;

/// The start page of the admin.
const ADMIN: &str = "/admin/";

/// Does this `Accept` ask for a page: it names HTML, and wants JSON no more than that?
fn wants_a_page(accept: &str) -> bool {
    let page = weight_of(accept, "text/html");
    page > 0.0 && page >= weight_of(accept, "application/json")
}

/// Send a browser at `/` to the admin. Both answers of `/` say that they depend on `Accept`, so a cache keeps them apart.
pub async fn landing(req: Request, next: Next) -> Response {
    let read = matches!(*req.method(), Method::GET | Method::HEAD);
    if req.uri().path() != "/" || !read {
        return next.run(req).await;
    }
    let accept = header_lines(req.headers(), "accept").join(",");
    let mut response = if wants_a_page(&accept) {
        Reply::Redirect(ADMIN.into()).into_response()
    } else {
        next.run(req).await
    };
    let vary = HeaderValue::from_static("accept");
    response.headers_mut().append(header::VARY, vary);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::routing::any;
    use axum::Router;
    use tower::ServiceExt;

    #[test]
    fn a_browser_wants_a_page_and_a_program_that_prefers_json_does_not() {
        for accept in [
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            "text/html",
            "application/json, text/html",
            "text/html;q=0.5, application/json;q=0.4",
        ] {
            assert!(wants_a_page(accept), "{accept}");
        }
        for accept in [
            "",
            "*/*",
            "application/json",
            "application/json, text/html;q=0.1",
            "text/html;q=0",
        ] {
            assert!(!wants_a_page(accept), "{accept}");
        }
    }

    // Closest existing test: `a_browser_at_the_root_is_sent_to_the_admin_before_and_after_the_setup` (`api/tests/root_address.rs`),
    // which reads the real routes; `/` has no other method there, so only this one shows that a write is never sent on.
    #[tokio::test]
    async fn only_a_read_of_the_root_is_sent_on() {
        let app = Router::new()
            .fallback(any(|| async { "the API" }))
            .layer(axum::middleware::from_fn(landing));
        for (method, path, want) in [
            ("GET", "/", (303, true)),
            ("HEAD", "/", (303, true)),
            ("POST", "/", (200, false)),
            ("GET", "/items/articles", (200, false)),
        ] {
            let req = Request::builder().method(method).uri(path);
            let req = req.header("accept", "application/xml");
            let req = req.header("accept", "text/html").body(Body::empty());
            let got = app.clone().oneshot(req.unwrap()).await.unwrap();
            let varies = got.headers().contains_key(header::VARY);
            assert_eq!((got.status().as_u16(), varies), want, "{method} {path}");
        }
    }
}
