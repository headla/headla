//! Cross-site request protection for the refresh cookie (OWASP CSRF Prevention Cheat Sheet,
//! "Fetch Metadata" and "Custom Request Headers"; ASVS 5.0.0 V3.5): a cookie request that does
//! not come from the admin itself is refused, and sign-in and sign-out are protected the same way.

mod common;

use common::cookies::*;
use common::{code, send_with};
use headla_testkit::with_env;
use headla_testkit::EDITOR_PW;
use serde_json::{json, Value};
use std::sync::Arc;

fn forged(jar: &str) -> Vec<(&'static str, Vec<(&'static str, &str)>)> {
    let base = vec![("cookie", jar), ("x-headla-csrf", "1")];
    let with = |extra: &[(&'static str, &'static str)]| {
        let mut h = base.clone();
        h.extend_from_slice(extra);
        h
    };
    vec![
        ("no custom header", vec![("cookie", jar)]),
        ("cross-site", with(&[("sec-fetch-site", "cross-site")])),
        ("same-site", with(&[("sec-fetch-site", "same-site")])),
        (
            "other origin",
            with(&[
                ("host", "cms.example.com"),
                ("origin", "https://evil.example"),
            ]),
        ),
        (
            "look-alike origin",
            with(&[
                ("host", "cms.example.com"),
                ("origin", "https://cms.example.com.evil.example"),
            ]),
        ),
    ]
}

#[tokio::test]
async fn a_cookie_request_that_does_not_come_from_the_admin_itself_is_refused() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let cookie = cookie_of(&admin_login(&s, true, None).await).unwrap_or_default();
        let jar = format!("{NAME}={cookie}");
        for (what, headers) in forged(&jar) {
            let a = send_with(&s, "POST", "/auth/refresh", None, json!({}), &headers).await;
            assert_eq!(
                (a.status, code(&a)),
                (403, json!("PERMISSION_DENIED")),
                "{what}"
            );
            assert!(
                a.header("set-cookie").is_empty(),
                "{what}: the cookie is not touched"
            );
        }
        // The cookie alone is not a credential for anything else.
        let jar_only = [("cookie", &jar[..])];
        let who = send_with(&s, "GET", "/users/me", None, Value::Null, &jar_only).await;
        assert_eq!(
            (who.status, code(&who)),
            (403, json!("PERMISSION_DENIED")),
            "anonymous"
        );
        // And the real thing still works afterwards: the refused attempts used nothing up.
        let ok = post(&s, "/auth/refresh", json!({}), Some(&cookie), true).await;
        assert_eq!(ok.status, 200);
    })
    .await;
}

#[tokio::test]
async fn cookie_sign_in_and_sign_out_are_protected_the_same_way() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let cookie = cookie_of(&admin_login(&s, true, None).await).unwrap_or_default();
        let login =
            json!({"email": "editor@example.com", "password": EDITOR_PW, "session": "cookie"});
        let a = post(&s, "/auth/login", login, None, false).await;
        assert_eq!(a.status, 403);
        // The other two ways to the cookie, from a page that managed to send the custom header (issue #1862).
        let login =
            json!({"email": "editor@example.com", "password": EDITOR_PW, "session": "cookie"});
        let ticket = json!({"ticket": "a ticket", "otp": "123456"});
        for (path, body) in [
            ("/auth/credentials/start", login),
            ("/auth/pending", ticket),
        ] {
            let foreign = [("x-headla-csrf", "1"), ("sec-fetch-site", "cross-site")];
            let a = send_with(&s, "POST", path, None, body, &foreign).await;
            assert_eq!(
                (a.status, code(&a)),
                (403, json!("PERMISSION_DENIED")),
                "{path}"
            );
            assert!(a.header("set-cookie").is_empty(), "{path}");
        }
        let out = post(&s, "/auth/logout", json!({}), Some(&cookie), false).await;
        assert_eq!(out.status, 403);
        // Refused, so the session is still there.
        let ok = post(&s, "/auth/refresh", json!({}), Some(&cookie), true).await;
        assert_eq!(ok.status, 200);
    })
    .await;
}
