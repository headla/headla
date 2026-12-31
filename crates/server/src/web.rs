//! The web admin (built from the `admin` crate and embedded at build time), served at `/admin`.

use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::Router;
use headla_api::AppState;

mod files {
    include!(concat!(env!("OUT_DIR"), "/admin_files.rs"));
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

fn lookup(path: &str) -> Option<&'static [u8]> {
    files::ADMIN_FILES
        .iter()
        .find(|(p, _)| *p == path)
        .map(|(_, b)| *b)
}

/// `/admin` (redirects to `/admin/`), `/admin/` and every `/admin/...` path.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin", get(redirect))
        .route("/admin/", get(serve))
        .route("/admin/{*path}", get(serve))
}

pub async fn redirect() -> Redirect {
    Redirect::permanent("/admin/")
}

/// `/admin/...`: a known file, or the app page for anything else (the admin's own routes).
pub async fn serve(uri: Uri) -> Response {
    let rest = uri
        .path()
        .trim_start_matches("/admin")
        .trim_start_matches('/');
    let (path, bytes) = match lookup(rest) {
        Some(b) if !rest.is_empty() => (rest, b),
        _ if rest.contains('.') => return (StatusCode::NOT_FOUND, "Not found").into_response(),
        _ => match lookup("index.html") {
            Some(b) => ("index.html", b),
            None => {
                return (
                    StatusCode::NOT_FOUND,
                    "The admin was not built into this binary",
                )
                    .into_response()
            }
        },
    };
    let cache = if path == "index.html" {
        "no-cache"
    } else {
        "public, max-age=3600"
    };
    (
        [
            (header::CONTENT_TYPE, content_type(path)),
            (header::CACHE_CONTROL, cache),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CONTENT_SECURITY_POLICY, CSP),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::X_FRAME_OPTIONS, "DENY"),
        ],
        bytes,
    )
        .into_response()
}

/// The Content-Security-Policy of every admin file: scripts only from this origin (and the
/// WebAssembly the admin is made of), no inline script, no framing, no plugins, requests only
/// to this origin. Style attributes are inline because the admin's components set them;
/// style sheets are only this origin's. Images may come from any address (the sign-in
/// picture is set in the settings) and from a `blob:` address, which is how the pictures of files are
/// shown: the page fetches the bytes with the sign-in token and makes the address itself, so it names
/// nothing that is not in the page (issue #3). OWASP Content Security Policy Cheat Sheet; OWASP REST
/// Security Cheat Sheet, "Security Headers". The `Referrer-Policy: no-referrer` also covers
/// the reset page, so its link secret is never sent on (OWASP Forgot Password Cheat Sheet,
/// "URL Tokens").
pub const CSP: &str =
    "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; \
style-src-attr 'unsafe-inline'; img-src 'self' blob: data: https: http:; font-src 'self'; \
connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'; object-src 'none'";

#[cfg(test)]
mod tests {
    use super::*;

    async fn headers_of(path: &str) -> axum::http::HeaderMap {
        let uri: Uri = path.parse().unwrap_or_default();
        serve(uri).await.headers().clone()
    }

    #[tokio::test]
    async fn every_admin_file_carries_the_security_headers() {
        for path in [
            "/admin/",
            "/admin/users/new",
            "/admin/set-password",
            "/admin/boot.js",
            "/admin/theme-init.js",
        ] {
            let h = headers_of(path).await;
            let get = |n: &str| {
                h.get(n)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string()
            };
            let csp = get("content-security-policy");
            assert!(csp.contains("frame-ancestors 'none'"), "{path}: {csp}");
            assert!(
                csp.contains("script-src 'self' 'wasm-unsafe-eval'"),
                "{path}"
            );
            assert!(!csp.contains("'unsafe-eval'"), "{path}");
            // The pictures of files are fetched with the sign-in token and shown from a `blob:` address (issue #3): the policy has to allow it.
            assert!(csp.contains("img-src 'self' blob: data:"), "{path}: {csp}");
            assert!(
                csp.contains("default-src 'none'") && csp.contains("base-uri 'none'"),
                "{path}"
            );
            assert_eq!(get("referrer-policy"), "no-referrer", "{path}");
            assert_eq!(get("x-content-type-options"), "nosniff", "{path}");
            assert_eq!(get("x-frame-options"), "DENY", "{path}");
        }
    }

    #[test]
    fn the_page_has_no_inline_script_the_policy_would_block() {
        let html = String::from_utf8_lossy(lookup("index.html").unwrap_or_default()).to_string();
        let scripts: Vec<&str> = html.split("<script").skip(1).collect();
        assert!(!scripts.is_empty());
        for s in scripts {
            let tag = s.split('>').next().unwrap_or("");
            assert!(tag.contains("src="), "an inline script: <script{tag}>");
        }
        assert!(lookup("boot.js").is_some());
        assert!(lookup("theme-init.js").is_some());
        // The head script that sets the theme runs before the stylesheet, so the first paint has the right one.
        let script = html.find("theme-init.js").unwrap_or(usize::MAX);
        let sheet = html.find("headla.css").unwrap_or(0);
        assert!(
            script < sheet,
            "theme-init.js has to come before the stylesheet"
        );
    }

    #[test]
    fn json_and_text_files_have_their_types() {
        assert_eq!(content_type("lucide/icons.json"), "application/json");
        assert_eq!(
            content_type("lucide/LICENSE.txt"),
            "text/plain; charset=utf-8"
        );
    }

    #[test]
    fn the_icon_licence_ships_with_the_admin() {
        let licence = lookup("lucide/LICENSE.txt").unwrap_or_default();
        let text = String::from_utf8_lossy(licence);
        assert!(text.contains("ISC License"), "{text}");
        assert!(lookup("lucide/icons.json").is_some_and(|b| b.len() > 100_000));
    }
}
