//! The callback of a sign-in with a provider, for `renewal.rs`: the browser gets the refresh cookie, and of the other headers a
//! new session comes with nothing twice (issue #1173 changed how the callback answers).
//!
//! The closest test is `a_new_person_signs_up_with_the_role_the_administrator_chose` (`crates/server/tests/provider_sign_in.rs`).
//! It cannot be extended for this: the merge gate runs only the tests of the crate a change is in, so the callback of
//! `headla-api` needs a test in `headla-api`.

use super::{app, send, PEER};
use headla_testkit::provider_server::{FakeProvider, Person};
use headla_testkit::{with_env, ADMIN_PW, PUBLIC_URL};
use serde_json::{json, Value};

#[tokio::test]
async fn a_provider_callback_sets_the_refresh_cookie_and_sends_the_browser_on() {
    with_env(true, |env| async move {
        let app = app(&env, (0, 0));
        let idp = FakeProvider::start().await.unwrap();
        let login = json!({"email": "admin@example.com", "password": ADMIN_PW});
        let admin = send(&app, PEER, ("POST", "/auth/login"), login, &[]).await;
        let admin = admin.body["data"]["access_token"].as_str().unwrap_or("");
        let bearer = format!("Bearer {admin}");
        let settings = json!({"enabled": true, "client_id": "client-1", "client_secret": "secret-1",
                              "issuer": idp.base(), "signup_enabled": true, "signup_role": "editor"});
        let route = ("PUT", "/auth/providers/google");
        let on = send(&app, PEER, route, settings, &[("authorization", &bearer)]).await;
        assert_eq!(on.status, 200, "{}", on.body);
        idp.sign_in_as(Person::new("g-1", "newcomer@example.com"));
        // The sign-up takes the connections of a sign-in, also for its save, which is a task of its own (issue #1978).
        let others = env.take_connections_of_others().await;
        let start = send(&app, PEER, ("POST", "/auth/google/start"), json!({}), &[]).await;
        let flow = start.all("set-cookie")[0].split(';').next().unwrap();
        let url = start.body["data"]["redirect"].as_str().unwrap();
        let back = idp.approve(url).unwrap();
        let path = back.strip_prefix(PUBLIC_URL).unwrap_or(&back);
        let landed = send(&app, PEER, ("GET", path), Value::Null, &[("cookie", flow)]).await;
        assert_eq!((landed.status, landed.all("location")), (303, vec!["/admin/"]));
        drop(others);
        let cookies = landed.all("set-cookie");
        let kept = |c: &&&str| c.starts_with("headla_refresh=") && !c.contains("Max-Age=0");
        assert_eq!(cookies.iter().filter(kept).count(), 1, "{cookies:?}");
        assert_eq!(landed.all("cache-control"), ["no-store"]);
    })
    .await;
}
