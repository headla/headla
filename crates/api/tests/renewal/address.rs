//! A renewal from an address the person's role may not be used from (issue #1173), for `renewal.rs`: a browser keeps its cookie,
//! because the session stays. The closest test is `a_locked_address_refuses_every_renewal_and_a_browser_keeps_its_cookie`
//! (`locked.rs`), which refuses before the token is looked up; it needs an address that is locked, so it cannot be extended.

use super::{app, from_browser, renewal_status, send, sign_out_headers, CLEARED};
use super::{OTHER, PEER};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::json;

#[tokio::test]
async fn a_refresh_from_outside_the_roles_list_keeps_the_cookie_and_the_session() {
    with_env(true, |env| async move {
        let app = app(&env, (0, 0));
        // Signed in with a named browser: only the same one may use a replaced cookie.
        let agent = ("user-agent", "Firefox");
        let login = json!({"email": "admin@example.com", "password": ADMIN_PW});
        let login = send(&app, PEER, ("POST", "/auth/login"), login, &[agent]).await;
        let token = login.body["data"]["refresh_token"].as_str();
        let r = token.unwrap().to_string();
        env.limit_role("administrator", "203.0.113.0/24")
            .await
            .unwrap();
        let outside = from_browser(&app, OTHER, "/auth/refresh", &r, true).await;
        assert_eq!(outside.status, 403, "{}", outside.body);
        assert_eq!(outside.body["code"], "PERMISSION_DENIED");
        assert_eq!(sign_out_headers(&outside), (vec![], vec![]));
        assert_eq!(renewal_status(&app, OTHER, &r).await, 403, "a body token");
        assert_eq!(renewal_status(&app, PEER, &r).await, 200, "from inside");
        // The replaced cookie, which a page that was left still sends: refused outside without using its grace up.
        for (peer, status) in [(OTHER, 403), (PEER, 200), (OTHER, 401)] {
            let cookie = format!("headla_refresh={r}");
            let headers = [("cookie", cookie.as_str()), ("x-headla-csrf", "1"), agent];
            let route = ("POST", "/auth/refresh");
            let raced = send(&app, peer, route, json!({}), &headers).await;
            assert_eq!(raced.status, status, "raced from {peer}: {}", raced.body);
        }
        // A token that no longer works still takes the cookie with it.
        let ended = from_browser(&app, PEER, "/auth/refresh", "made up", true).await;
        assert_eq!(ended.status, 401, "{}", ended.body);
        assert_eq!(sign_out_headers(&ended), (vec![CLEARED], vec![]));
    })
    .await;
}

/// Closest test: the one above, which signs in as an API client and before the role has its list. The two rules of a browser sign-in
/// meet here: whoever may use the admin (issue #1119) is asked with the address the browser came from, not without one.
#[tokio::test]
async fn a_browser_inside_the_roles_list_signs_in_and_renews() {
    with_env(true, |env| async move {
        let app = app(&env, (0, 0));
        env.limit_role("administrator", "203.0.113.0/24")
            .await
            .unwrap();
        let headers = [("x-headla-csrf", "1"), ("user-agent", "Firefox")];
        for path in ["/auth/login", "/auth/password/start"] {
            let login =
                json!({"email": "admin@example.com", "password": ADMIN_PW, "session": "cookie"});
            let outside = send(&app, OTHER, ("POST", path), login.clone(), &headers).await;
            assert_eq!(outside.status, 403, "{path}: {}", outside.body);
            let inside = send(&app, PEER, ("POST", path), login, &headers).await;
            assert_eq!(inside.status, 200, "{path}: {}", inside.body);
            let cookie = inside.all("set-cookie")[0].split(';').next().unwrap();
            let headers = [headers[0], headers[1], ("cookie", cookie)];
            let route = ("POST", "/auth/refresh");
            // The first renews; the second still sends the replaced cookie.
            for step in ["renewed", "raced"] {
                let again = send(&app, PEER, route, json!({}), &headers).await;
                assert_eq!(again.status, 200, "{path} {step}: {}", again.body);
            }
        }
    })
    .await;
}
