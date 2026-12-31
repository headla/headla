//! The other ways a browser signs in: a method's own start, a provider's callback, and the code of the second factor after a provider.

use super::{common, rig, Answer, Rig, EDITOR, REFUSED};
use headla_testkit::provider_server::{FakeProvider, Person};
use headla_testkit::{with_env, PUBLIC_URL};
use serde_json::{json, Value};

const MAKER: &str = "maker@example.com";

/// The person at the provider signs in to the admin: the callback's answer.
async fn by_provider(rig: &Rig, idp: &FakeProvider, cookies: &[(&str, &str)]) -> Answer {
    let start = ("POST", "/auth/google/start");
    let begun = rig.browser(start, None, json!({}), &[]).await;
    assert_eq!(begun.status, 200, "{}", begun.body);
    let flow = begun.cookie("headla_flow").expect("the flow");
    let to = begun.body["data"]["redirect"].as_str().unwrap_or_default();
    let back = idp.approve(to).expect("the provider");
    let path = back.strip_prefix(PUBLIC_URL).unwrap_or(&back);
    let mut jar = vec![("headla_flow", flow.as_str())];
    jar.extend(cookies);
    let done = rig.browser(("GET", path), None, Value::Null, &jar).await;
    assert_eq!(done.status, 303, "{}", done.body);
    assert_eq!(done.all("cache-control"), ["no-store"]);
    done
}

/// The person turns two-factor sign-in on with an API session: their recovery codes.
async fn second_factor(rig: &Rig, token: &str) -> Vec<String> {
    let setup = common::send(&rig.app, "POST", "/auth/2fa/setup", Some(token), "").await;
    let secret = setup.1["data"]["secret"].as_str().unwrap_or_default();
    let code = headla_services::auth::twofactor::current_code(secret).await;
    let body = json!({ "code": code.unwrap_or_default() }).to_string();
    let (st, v) = common::send(&rig.app, "POST", "/auth/2fa/enable", Some(token), &body).await;
    assert_eq!(st, 200, "{v}");
    let codes = v["data"]["recovery_codes"].as_array().cloned();
    let codes = codes.unwrap_or_default();
    codes
        .iter()
        .filter_map(|c| c.as_str().map(String::from))
        .collect()
}

/// The provider sign-in of a person with a second factor, finished with `code`, from a browser or from an API client.
async fn with_code(rig: &Rig, idp: &FakeProvider, code: &str, browser: bool) -> Answer {
    let waits = by_provider(rig, idp, &[]).await;
    let to = waits.all("location")[0].to_string();
    let ticket = to.split_once("#pending=").expect("a ticket").1;
    let body = json!({"ticket": ticket, "otp": code});
    if browser {
        let finish = ("POST", "/auth/pending");
        return rig.browser(finish, None, body, &[]).await;
    }
    let text = body.to_string();
    let (status, body) = common::send(&rig.app, "POST", "/auth/pending", None, &text).await;
    Answer {
        status,
        headers: vec![],
        body,
    }
}

#[tokio::test]
async fn every_other_sign_in_method_in_browser_mode_is_refused_too() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let idp = FakeProvider::start().await.expect("the provider");
        let on = json!({"enabled": true, "client_id": "client-1", "client_secret": "secret-1", "issuer": idp.base(),
                        "signup_enabled": true, "signup_role": "editor"});
        rig.admin("PUT", "/auth/providers/google", on).await;
        idp.sign_in_as(Person::new("g-1119", MAKER));
        let open = by_provider(&rig, &idp, &[]).await;
        assert_eq!(open.all("location"), ["/admin/"]);
        let had = open.cookie("headla_refresh").expect("a session");
        // Signing in again from the same browser ends the session it had.
        let again = by_provider(&rig, &idp, &[("headla_refresh", &had)]).await;
        let had = again.cookie("headla_refresh").expect("a session");
        assert_eq!(rig.sessions(MAKER).await, 1);

        rig.switch("editor", false).await;
        let start = "/auth/password/start";
        rig.editor_opens(start, &[]).await.assert_refused();
        assert_eq!(rig.sessions(EDITOR).await, 0);
        let refused = by_provider(&rig, &idp, &[]).await;
        assert_eq!(refused.all("location"), ["/admin/?sign_in_error=no_admin"]);
        assert_eq!(refused.cookie("headla_refresh"), None);
        assert_eq!(rig.sessions(MAKER).await, 1, "only the one from before");

        rig.switch("editor", true).await;
        let renewed = rig.renew(&had).await;
        let access = renewed.body["data"]["access_token"].as_str().expect("on");
        let codes = second_factor(&rig, access).await;
        let sessions = rig.sessions(MAKER).await;
        rig.switch("editor", false).await;
        with_code(&rig, &idp, &codes[0], true).await.assert_refused();
        assert_eq!(rig.sessions(MAKER).await, sessions);
        // Without the admin's header the same step answers an API client, who gets the tokens.
        let api = with_code(&rig, &idp, &codes[1], false).await;
        assert!(api.body["data"]["refresh_token"].is_string(), "{}", api.body);
        rig.switch("editor", true).await;
        let open = with_code(&rig, &idp, &codes[2], true).await;
        assert!(open.cookie("headla_refresh").is_some(), "{}", open.body);
        assert!(!open.body.to_string().contains(REFUSED));
    })
    .await;
}

/// Closest test: `an_unknown_method_and_a_step_a_method_does_not_have_are_404` in `crates/server/tests/auth_methods_routes.rs`, whose
/// crate the merge gate does not run for a change of this one.
#[tokio::test]
async fn a_method_without_a_callback_answers_404() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        for method in ["GET", "POST"] {
            let path = "/auth/password/callback";
            let (st, v) = common::send(&rig.app, method, path, None, "{}").await;
            assert_eq!(
                (st, &v["code"]),
                (404, &json!("UNKNOWN_ROUTE")),
                "{method}: {v}"
            );
        }
    })
    .await;
}

/// Issue #1520. Closest test: `a_flow_that_is_not_the_browsers_own_is_refused` in `crates/server/tests/provider_sign_in.rs`, whose crate
/// the merge gate does not run for a change of this one.
#[tokio::test]
async fn a_callback_with_a_parameter_given_twice_ends_in_the_admin_like_every_failed_sign_in() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let jar = [("headla_flow", "a-flow")];
        let twice = "/auth/google/callback?code=a&code=b&state=s";
        let done = rig.browser(("GET", twice), None, Value::Null, &jar).await;
        assert_eq!(done.status, 303, "{}", done.body);
        assert_eq!(done.all("location"), ["/admin/?sign_in_error=failed"]);
        assert_eq!(done.all("cache-control"), ["no-store"]);
        assert_eq!(done.all("referrer-policy"), ["no-referrer"]);
        let cleared = done.all("set-cookie");
        assert!(
            cleared.len() == 1 && cleared[0].starts_with("headla_flow=;"),
            "{cleared:?}"
        );
        // No browser comes back from a provider to these: they answer the refusal itself.
        for (method, path) in [
            ("POST", twice),
            ("GET", "/auth/password/callback?code=a&code=b"),
            ("GET", "/auth/methods?code=a&code=b"),
        ] {
            let (st, v) = common::send(&rig.app, method, path, None, "{}").await;
            let code = &v["code"];
            assert_eq!(
                (st, code),
                (400, &json!("INVALID_QUERY_PARAMETER")),
                "{path}: {v}"
            );
        }
    })
    .await;
}

/// Closest test: `every_other_sign_in_method_in_browser_mode_is_refused_too` above, which gets the refusals; it is at the length limit
/// of a function, and this one reads the document.
#[test]
fn every_way_to_open_a_browser_session_describes_the_refusal() {
    for path in [
        "/auth/login",
        "/auth/refresh",
        "/auth/pending",
        "/auth/{method}/start",
    ] {
        let answers = &common::DOC.doc()["paths"][path]["post"]["responses"];
        let said = answers["403"]["description"].as_str().unwrap_or_default();
        assert!(said.contains("use the admin"), "{path}: {answers}");
    }
}
