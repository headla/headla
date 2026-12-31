//! A locked address at `/auth/refresh` and `/auth/logout` (issue #627), for `renewal.rs`: every token is refused before it is
//! looked up, a browser keeps its cookie on a refused renewal, and a refused sign-out still clears a browser that sends the
//! CSRF header. These extend the helpers of `renewal.rs` (the closest tests there cover the same paths unlocked).

use super::{
    app, from_browser, lock, refresh_token, renewal_status, sign_out_headers, with_token, CLEARED,
    OTHER, PEER,
};
use headla_testkit::with_env;

#[tokio::test]
async fn a_locked_address_refuses_every_renewal_and_a_browser_keeps_its_cookie() {
    with_env(true, |env| async move {
        let app = app(&env, (0, 0));
        let r = refresh_token(&app, PEER).await;
        lock(&app, PEER).await;
        let locked = with_token(&app, PEER, "/auth/refresh", &r, &[]).await;
        assert_eq!(locked.status, 429, "a right token too: {}", locked.body);
        assert_eq!(sign_out_headers(&locked), (vec![], vec![]));
        let browser = from_browser(&app, PEER, "/auth/refresh", &r, true).await;
        assert_eq!(browser.status, 429, "{}", browser.body);
        assert_eq!(
            sign_out_headers(&browser),
            (vec![], vec![]),
            "the cookie stays"
        );
        // A renewal that looks nothing up (no cookie, or no CSRF header) is refused as locked too (#831).
        let none = super::send(
            &app,
            PEER,
            ("POST", "/auth/refresh"),
            serde_json::json!({}),
            &[],
        )
        .await;
        assert_eq!(none.status, 429, "no cookie: {}", none.body);
        let forged = from_browser(&app, PEER, "/auth/refresh", &r, false).await;
        assert_eq!(forged.status, 429, "no CSRF header: {}", forged.body);
        // The session was never looked up: it still renews from an address that is not locked.
        assert_eq!(renewal_status(&app, OTHER, &r).await, 200);
    })
    .await;
}

#[tokio::test]
async fn a_locked_sign_out_clears_only_a_browser_that_sends_the_csrf_header() {
    with_env(true, |env| async move {
        let app = app(&env, (0, 0));
        let r = refresh_token(&app, PEER).await;
        lock(&app, PEER).await;
        // A body token, with or without the CSRF header: refused, with no browser headers.
        for headers in [vec![], vec![("x-headla-csrf", "1")]] {
            let out = with_token(&app, PEER, "/auth/logout", &r, &headers).await;
            assert_eq!(out.status, 429, "{headers:?}: {}", out.body);
            assert_eq!(sign_out_headers(&out), (vec![], vec![]), "{headers:?}");
        }
        let forged = from_browser(&app, PEER, "/auth/logout", &r, false).await;
        assert_eq!(forged.status, 429, "{}", forged.body);
        assert_eq!(
            sign_out_headers(&forged),
            (vec![], vec![]),
            "no CSRF header"
        );
        let out = from_browser(&app, PEER, "/auth/logout", &r, true).await;
        assert_eq!(out.status, 429, "{}", out.body);
        assert_eq!(sign_out_headers(&out), (vec![CLEARED], vec!["\"storage\""]));
        assert_eq!(renewal_status(&app, OTHER, &r).await, 200, "not looked up");
    })
    .await;
}
