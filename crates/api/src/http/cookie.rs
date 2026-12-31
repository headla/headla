//! The refresh cookie of the web admin and the checks that protect it against cross-site
//! requests.
//!
//! The cookie is `HttpOnly` (scripts cannot read it), `Secure`, `SameSite=Strict` and has the
//! `__Host-` prefix, which binds it to this host: the browser refuses it without `Secure`, with
//! a `Domain`, or with a path other than `/` (OWASP Session Management Cheat Sheet: "Cookie
//! Name Prefixes", RFC 6265bis section 4.1.3). The prefix needs `Path=/`, so the browser sends
//! the cookie with every request to this host; the server reads it only on the sign-in,
//! refresh and sign-out routes (the Bearer header is what authenticates everything else).
//!
//! The prefix is used when the project's public address is `https://`. Browsers refuse a
//! prefixed cookie over plain `http://`, even on `localhost`, so a development server at an
//! `http://` address uses the name without the prefix. On this machine (`localhost`, a loopback
//! address) it also goes without `Secure`: WebKit (Safari) does not store a `Secure` cookie from
//! plain http, not even on `localhost`, so the admin signed out on every reload there (issue
//! #263). Every other `http://` address keeps `Secure` (issue #433): it is a TLS proxy in front
//! that nobody named in `HEADLA_PUBLIC_URL`, and the cookie must not travel over plain http.
//! Only the name of the configured kind is ever read, so a cookie of the other kind that
//! another site managed to plant is ignored.
//!
//! Requests that use the cookie must carry the custom header `X-Headla-Csrf`: a page of
//! another origin cannot add it without a CORS preflight, which this server does not allow
//! (OWASP CSRF Prevention Cheat Sheet, "Employing Custom Request Headers for AJAX/API"). When
//! the browser says where a request comes from (`Sec-Fetch-Site`, `Origin`) it must be this
//! origin ("Fetch Metadata headers" and "Using Standard Headers to Verify Origin").

use axum::http::{header, HeaderMap};
use headla_core::ApiError;

/// The name of a cookie and whether it carries `Secure`. Only the name is matched when a request is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name {
    text: &'static str,
    secure: bool,
}

impl Name {
    /// The name as it appears in the `Cookie` and `Set-Cookie` headers.
    pub fn as_str(self) -> &'static str {
        self.text
    }

    /// The `Secure` attribute, with its `; ` (empty for this machine at a plain-http address).
    fn secure(self) -> &'static str {
        if self.secure {
            "Secure; "
        } else {
            ""
        }
    }
}

/// The refresh cookie when the project is served over HTTPS.
pub const HOST_COOKIE: Name = Name {
    text: "__Host-headla_refresh",
    secure: true,
};
/// The refresh cookie for a development server at an `http://` address on this machine.
pub const PLAIN_COOKIE: Name = Name {
    text: "headla_refresh",
    secure: false,
};
/// The header a cookie request must carry.
pub const CSRF_HEADER: &str = "x-headla-csrf";

/// How the project at `public_url` is reached: over HTTPS, or over plain http at an address on this machine (issue #433: any
/// other http address is a TLS proxy in front, or a mistake, and the cookie keeps `Secure` there).
fn kind(public_url: &str) -> (bool, bool) {
    let url = public_url.trim();
    let https = url
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    let local =
        !https && headla_core::transport::is_local_host(&headla_core::transport::host_of(url));
    (https, local)
}

/// The refresh cookie for a project at `public_url`.
pub fn name(public_url: &str) -> Name {
    match kind(public_url) {
        (true, _) => HOST_COOKIE,
        (false, local) => Name {
            secure: !local,
            ..PLAIN_COOKIE
        },
    }
}

/// The refresh token in the request's `Cookie` header (the cookie called `name`), if any.
pub fn read(headers: &HeaderMap, name: Name) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|line| line.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(n, value)| *n == name.text && !value.is_empty())
        .map(|(_, value)| value.to_string())
}

/// The `Set-Cookie` value that stores `token`. `max_age` is the seconds it lasts; None makes
/// a session cookie that goes when the browser closes ("Keep me signed in" off).
pub fn set(name: Name, token: &str, max_age: Option<i64>) -> String {
    let age = max_age.map_or(String::new(), |s| format!("; Max-Age={}", s.max(0)));
    format!(
        "{}={token}; Path=/; {}HttpOnly; SameSite=Strict{age}",
        name.text,
        name.secure()
    )
}

/// The `Set-Cookie` value that removes the cookie.
pub fn clear(name: Name) -> String {
    format!(
        "{}=; Path=/; {}HttpOnly; SameSite=Strict; Max-Age=0",
        name.text,
        name.secure()
    )
}

/// The cookie that keeps a sign-in with a provider tied to the browser that began it.
pub fn flow_name(public_url: &str) -> Name {
    let refresh = name(public_url);
    let text = if refresh == HOST_COOKIE {
        "__Host-headla_flow"
    } else {
        "headla_flow"
    };
    Name { text, ..refresh }
}

/// The `Set-Cookie` value that ties a sign-in with a provider to this browser for `seconds`. It is `SameSite=Lax`, not `Strict`: the
/// provider sends the browser back with a top-level navigation from another site, and a strict cookie would not come with it.
pub fn flow_set(name: Name, secret: &str, seconds: u64) -> String {
    format!(
        "{}={secret}; Path=/; {}HttpOnly; SameSite=Lax; Max-Age={seconds}",
        name.text,
        name.secure()
    )
}

/// The `Set-Cookie` value that removes the flow cookie.
pub fn flow_clear(name: Name) -> String {
    format!(
        "{}=; Path=/; {}HttpOnly; SameSite=Lax; Max-Age=0",
        name.text,
        name.secure()
    )
}

fn refused() -> ApiError {
    ApiError::ForbiddenBecause("This request must come from the Headla admin itself.".into())
}

/// `https://host:port` or `http://host` as `host:port`.
fn authority(origin: &str) -> &str {
    origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .unwrap_or(origin)
}

/// Check that a request does not come from a page of another origin: a browser says where it comes from, and that must be this
/// server. A program sends neither header and passes. The first set-up asks for this alone (issue #1862): it takes a program too.
pub fn from_own_page(headers: &HeaderMap) -> Result<(), ApiError> {
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    if let Some(site) = text("sec-fetch-site") {
        if site != "same-origin" && site != "none" {
            return Err(refused());
        }
    }
    if let Some(origin) = text("origin") {
        let host = text("host").unwrap_or("");
        if host.is_empty() || !authority(origin).eq_ignore_ascii_case(host) {
            return Err(refused());
        }
    }
    Ok(())
}

/// Check a request that uses the cookie: the custom header is there, and it comes [`from_own_page`].
pub fn check_csrf(headers: &HeaderMap) -> Result<(), ApiError> {
    let sent = headers.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
    if sent.is_none_or(str::is_empty) {
        return Err(refused());
    }
    from_own_page(headers)
}

#[cfg(test)]
#[path = "cookie_tests.rs"]
mod tests;
