//! The refresh cookie of the web admin through the real router (OWASP Session Management
//! Cheat Sheet, "Cookies" and "Session Expiration"; OWASP CSRF Prevention Cheat Sheet;
//! ASVS 5.0.0 V7.2.4): the cookie has every attribute, the refresh token is never in the answer,
//! refresh works through the cookie alone, a request that does not come from the admin itself
//! is refused, signing out clears the cookie and the browser's storage, and a token in the URL
//! is not read (#64).

mod common;

use common::cookies::*;
use common::{call, code, me, send_with, CHROME, FIREFOX};
use headla_testkit::with_env;
use headla_testkit::EDITOR_PW;
use serde_json::{json, Value};
use std::sync::Arc;

#[tokio::test]
async fn the_cookie_has_every_attribute_and_the_refresh_token_is_not_in_the_answer() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let a = admin_login(&s, true, None).await;
        assert_eq!(a.status, 200, "{}", a.body);
        let token = cookie_of(&a).unwrap_or_default();
        assert_eq!(token.len(), 64, "a secret of 244 random bits");
        let set = a.first("set-cookie");
        // OWASP Session Management Cheat Sheet: __Host- prefix, Secure, HttpOnly, SameSite=Strict.
        assert_eq!(
            set,
            format!("{NAME}={token}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=86400")
        );
        assert!(a.body["data"].get("refresh_token").is_none(), "{}", a.body);
        assert!(!a.body.to_string().contains(&token));
        assert_eq!(a.first("cache-control"), "no-store");
        assert!(a.body["data"]["access_token"]
            .as_str()
            .is_some_and(|t| !t.is_empty()));
    })
    .await;
}

#[tokio::test]
async fn without_keep_me_signed_in_the_cookie_goes_when_the_browser_closes() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let a = admin_login(&s, false, None).await;
        assert_eq!(a.status, 200);
        let set = a.first("set-cookie");
        assert!(
            set.starts_with(NAME) && !set.contains("Max-Age") && !set.contains("Expires"),
            "{set}"
        );
        assert!(
            set.contains("HttpOnly") && set.contains("Secure") && set.contains("SameSite=Strict")
        );
    })
    .await;
}

#[tokio::test]
async fn an_api_client_gets_its_refresh_token_in_the_answer_and_no_cookie() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let body = json!({"email": "editor@example.com", "password": EDITOR_PW});
        let a = send_with(&s, "POST", "/auth/login", None, body, &[]).await;
        assert_eq!(a.status, 200);
        assert_eq!(
            a.body["data"]["refresh_token"].as_str().map(str::len),
            Some(64)
        );
        assert!(a.header("set-cookie").is_empty());
        // And it refreshes with the token in the body, with no CSRF header.
        let token = a.body["data"]["refresh_token"].as_str().unwrap_or("");
        let r = send_with(
            &s,
            "POST",
            "/auth/refresh",
            None,
            json!({"refresh_token": token}),
            &[],
        )
        .await;
        assert_eq!(r.status, 200, "{}", r.body);
        assert!(
            r.body["data"]["refresh_token"].as_str().is_some() && r.header("set-cookie").is_empty()
        );
    })
    .await;
}

#[tokio::test]
async fn refresh_works_through_the_cookie_only_and_the_cookie_is_replaced_each_time() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let first = cookie_of(&admin_login(&s, true, None).await).unwrap_or_default();
        let r = post(&s, "/auth/refresh", json!({}), Some(&first), true).await;
        assert_eq!(r.status, 200, "{}", r.body);
        let second = cookie_of(&r).unwrap_or_default();
        assert!(!second.is_empty() && second != first, "a new refresh token");
        assert!(r.body["data"].get("refresh_token").is_none());
        let access = r.body["data"]["access_token"].as_str().unwrap_or("");
        assert_eq!(me(&s, access).await.status, 200);
        // The old cookie is dead, and the answer removes it from the browser.
        let old = post(&s, "/auth/refresh", json!({}), Some(&first), true).await;
        assert_eq!((old.status, code(&old)), (401, json!("INVALID_TOKEN")));
        assert!(
            old.first("set-cookie").contains("Max-Age=0"),
            "{:?}",
            old.headers
        );
        // No cookie and no token: nothing to refresh with.
        let none = post(&s, "/auth/refresh", json!({}), None, true).await;
        assert_eq!(none.status, 401);
    })
    .await;
}

// Issue #418. The closest test is `refresh_works_through_the_cookie_only_and_the_cookie_is_replaced_each_time` above: it signs in with
// no `User-Agent`, as a script would, and holds that the replaced cookie is refused at once; a browser names itself, so its race
// with its own renewal needs a sign-in of its own.
#[tokio::test]
async fn a_browser_that_raced_its_own_renewal_gets_an_access_token_and_keeps_the_new_cookie() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let login = json!({"email": "editor@example.com", "password": EDITOR_PW, "session": "cookie", "remember": true});
        let first = cookie_of(&as_browser(&s, "/auth/login", login, None, CHROME).await).unwrap_or_default();
        let renewed = as_browser(&s, "/auth/refresh", json!({}), Some(&first), CHROME).await;
        let second = cookie_of(&renewed).unwrap_or_default();
        assert!(renewed.status == 200 && !second.is_empty() && second != first, "{}", renewed.body);
        // Another browser with the replaced cookie gets nothing, and the answer removes the cookie.
        let other = as_browser(&s, "/auth/refresh", json!({}), Some(&first), FIREFOX).await;
        assert_eq!((other.status, code(&other)), (401, json!("INVALID_TOKEN")));
        assert!(other.first("set-cookie").contains("Max-Age=0"));
        // The next page sends the replaced cookie before the answer with the new one has arrived: an access token, no cookie.
        let raced = as_browser(&s, "/auth/refresh", json!({}), Some(&first), CHROME).await;
        assert_eq!(raced.status, 200, "{}", raced.body);
        assert!(raced.header("set-cookie").is_empty(), "{:?}", raced.headers);
        assert_eq!(raced.first("cache-control"), "no-store");
        assert!(raced.body["data"].get("refresh_token").is_none());
        let access = raced.body["data"]["access_token"].as_str().unwrap_or("");
        assert_eq!(me(&s, access).await.status, 200);
        // A second raced use is refused, also from the same browser: the replaced cookie gives one access token at most.
        let again = as_browser(&s, "/auth/refresh", json!({}), Some(&first), CHROME).await;
        assert_eq!((again.status, code(&again)), (401, json!("INVALID_TOKEN")));
        // The new cookie is the one that renews.
        let next = as_browser(&s, "/auth/refresh", json!({}), Some(&second), CHROME).await;
        assert_eq!(next.status, 200, "{}", next.body);
    })
    .await;
}

/// Requests that carry the cookie but do not come from the admin itself, with what is wrong.
#[tokio::test]
async fn signing_out_clears_the_cookie_and_the_browsers_storage_and_ends_the_session() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let cookie = cookie_of(&admin_login(&s, true, None).await).unwrap_or_default();
        let out = post(&s, "/auth/logout", json!({}), Some(&cookie), true).await;
        assert_eq!(out.status, 204);
        assert!(
            out.first("set-cookie").starts_with(&format!("{NAME}=;"))
                && out.first("set-cookie").contains("Max-Age=0")
        );
        assert_eq!(out.first("clear-site-data"), "\"storage\"");
        let after = post(&s, "/auth/refresh", json!({}), Some(&cookie), true).await;
        assert_eq!(after.status, 401, "the session is gone on the server");
        // Signing out with no cookie at all still leaves the browser clean.
        let again = post(&s, "/auth/logout", json!({}), None, true).await;
        assert_eq!(again.status, 204);
        assert_eq!(again.first("clear-site-data"), "\"storage\"");
    })
    .await;
}

#[tokio::test]
async fn signing_in_again_from_the_same_browser_ends_the_session_it_had() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let first = cookie_of(&admin_login(&s, true, None).await).unwrap_or_default();
        let wrong = json!({"email": "editor@example.com", "password": "wrong wrong wrong", "session": "cookie"});
        let failed = post(&s, "/auth/login", wrong, Some(&first), true).await;
        assert_eq!(failed.status, 401);
        // A failed sign-in ends nothing: the cookie still refreshes (and is replaced).
        let r = post(&s, "/auth/refresh", json!({}), Some(&first), true).await;
        assert_eq!(r.status, 200, "{}", r.body);
        let current = cookie_of(&r).unwrap_or_default();
        // A successful sign-in from the same browser ends the session it had.
        let second = cookie_of(&admin_login(&s, true, Some(&current)).await).unwrap_or_default();
        assert_ne!(current, second);
        let old = post(&s, "/auth/refresh", json!({}), Some(&current), true).await;
        assert_eq!(old.status, 401, "ASVS V7.2.4: the previous session token is terminated");
        assert_eq!(post(&s, "/auth/refresh", json!({}), Some(&second), true).await.status, 200);
    })
    .await;
}

#[tokio::test]
async fn a_token_in_the_url_is_not_read() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at(HTTPS));
        let a = admin_login(&s, true, None).await;
        let access = a.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        assert_eq!(me(&s, &access).await.status, 200);
        let in_url = send_with(
            &s,
            "GET",
            &format!("/users/me?access_token={access}"),
            None,
            Value::Null,
            &[],
        )
        .await;
        assert_eq!(
            (in_url.status, code(&in_url)),
            (403, json!("PERMISSION_DENIED")),
            "as if no token was sent"
        );
        let items = send_with(
            &s,
            "GET",
            &format!("/auth/sessions?access_token={access}"),
            None,
            Value::Null,
            &[],
        )
        .await;
        assert_ne!(items.status, 200);
        assert_eq!(
            call(&s, "GET", "/auth/sessions", &access).await.status,
            200,
            "the header still works"
        );
    })
    .await;
}

#[tokio::test]
async fn a_project_at_an_http_address_uses_the_name_without_the_prefix() {
    with_env(true, |env| async move {
        // Browsers refuse a prefixed cookie over plain http, even on localhost.
        let s = Arc::new(env.offline_services());
        let a = admin_login(&s, true, None).await;
        assert_eq!(a.status, 200, "{}", a.body);
        let set = a.first("set-cookie");
        assert!(set.starts_with("headla_refresh="), "{set}");
        // Plain http (issue #263): no `Secure`, because WebKit does not store a Secure cookie from plain http.
        assert!(
            set.contains("; HttpOnly; SameSite=Strict") && !set.contains("Secure"),
            "{set}"
        );
        let token = set
            .strip_prefix("headla_refresh=")
            .and_then(|r| r.split(';').next())
            .unwrap_or("");
        let h = [
            ("x-headla-csrf", "1"),
            ("cookie", &format!("headla_refresh={token}")[..]),
        ];
        let r = send_with(&s, "POST", "/auth/refresh", None, json!({}), &h).await;
        assert_eq!(r.status, 200, "{}", r.body);
        // A cookie of the other kind is not read here.
        let other = format!("__Host-headla_refresh={token}");
        let h = [("x-headla-csrf", "1"), ("cookie", &other[..])];
        let r = send_with(&s, "POST", "/auth/refresh", None, json!({}), &h).await;
        assert_eq!(r.status, 401);
    })
    .await;
}
