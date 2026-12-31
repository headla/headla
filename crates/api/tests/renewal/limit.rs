//! How the rate-limit layer counts requests (issue #627), for `renewal.rs`: the ping never, a POST and the token endpoints
//! on the write limit of the client address. These extend the router and helpers of `renewal.rs` (the closest tests there
//! cover the handlers; these cover the layer in front of them).

use super::{app, send, with_token, OTHER, PEER};
use headla_services::Origin;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};

#[tokio::test]
async fn the_ping_is_never_counted() {
    with_env(true, |env| async move {
        let app = app(&env, (1, 0));
        for n in 0..3 {
            let ping = send(&app, PEER, ("GET", "/server/ping"), Value::Null, &[]).await;
            assert_eq!(ping.status, 200, "ping {n}");
        }
        let read = send(&app, PEER, ("GET", "/items/articles"), Value::Null, &[]).await;
        assert_ne!(
            read.status, 429,
            "the one read of the minute: {}",
            read.body
        );
        let over = send(&app, PEER, ("GET", "/items/articles"), Value::Null, &[]).await;
        assert_eq!(over.status, 429, "{}", over.body);
    })
    .await;
}

#[tokio::test]
async fn a_post_and_the_token_endpoints_count_on_the_write_limit_of_the_address() {
    with_env(true, |env| async move {
        let app = app(&env, (0, 1));
        let wrong = json!({"email": "admin@example.com", "password": "not the password"});
        let first = send(&app, PEER, ("POST", "/auth/login"), wrong.clone(), &[]).await;
        assert_eq!(first.status, 401, "{}", first.body);
        let second = send(&app, PEER, ("POST", "/auth/login"), wrong, &[]).await;
        assert_eq!(second.status, 429, "a POST is a write: {}", second.body);
        let refresh = with_token(&app, PEER, "/auth/refresh", "made up", &[]).await;
        assert_eq!(refresh.status, 429, "the same address: {}", refresh.body);
        let elsewhere = with_token(&app, OTHER, "/auth/refresh", "made up", &[]).await;
        assert_eq!(elsewhere.status, 401, "another address: {}", elsewhere.body);
        let over = with_token(&app, OTHER, "/auth/logout", "made up", &[]).await;
        assert_eq!(
            over.status, 429,
            "refresh and logout share the write count: {}",
            over.body
        );
        // A person's own token beside the refresh token opens no other count.
        let auth = env.offline_services().auth;
        let person = auth.login("admin@example.com", ADMIN_PW, Origin::default());
        let bearer = format!("Bearer {}", person.await.unwrap().access_token);
        let own = [("authorization", bearer.as_str())];
        for uri in ["/auth/refresh", "/auth/logout"] {
            let counted = with_token(&app, OTHER, uri, "made up", &own).await;
            assert_eq!(counted.status, 429, "{uri}: {}", counted.body);
        }
        let reads = send(&app, OTHER, ("GET", "/server/ping"), Value::Null, &[]).await;
        assert_eq!(reads.status, 200);
    })
    .await;
}
