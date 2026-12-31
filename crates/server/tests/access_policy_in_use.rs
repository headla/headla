//! What an attached access policy does (issue #1368), through the real router and PostgreSQL: a member of the role gains and loses its
//! grants with the next request, and the policy cannot be deleted while a role has it.
//!
//! Closest existing tests: those of `access_policy_attach.rs`, which are about the two requests; with these that file would pass the
//! 300-line limit. `detaching_takes_effect_on_the_next_request` in `crates/services/tests/rls/attached_policies.rs` plants the links with
//! SQL and clears the cache itself, so it cannot show that the requests do.

mod common;

use common::policies::with_policy;
use common::{send, token, Services};
use headla_testkit::with_env;
use serde_json::{json, Value};

const EMAIL: &str = "member@example.com";
const PASSWORD: &str = "a member of a role 1368";

/// The status of one request; what it answers.
async fn status(s: &Services, (method, uri): (&str, &str), who: &str, body: Value) -> (u16, Value) {
    let a = send(s, method, uri, Some(who), body).await;
    (a.status, a.body)
}

/// The id of a new thing at `path`.
async fn made(s: &Services, admin: &str, path: &str, body: Value) -> String {
    let (st, body) = status(s, ("POST", path), admin, body).await;
    assert_eq!(st, 200, "{path}: {body}");
    let id = body["data"]["id"].clone();
    id.as_str().map_or_else(|| id.to_string(), String::from)
}

/// `policy` gets the grant `effect` to read the uploaded files, which the public may not.
async fn grant(s: &Services, admin: &str, policy: &str, effect: &str) {
    let body =
        json!({"role": policy, "collection": "files", "privilege": "select", "effect": effect});
    made(s, admin, "/permissions", body).await;
}

/// The status a member gets for the files.
async fn reads(s: &Services, member: &str) -> u16 {
    status(s, ("GET", "/files"), member, Value::Null).await.0
}

/// With one access token, over every answer the server may have cached.
#[tokio::test]
async fn a_member_gains_the_policy_on_the_next_request_and_loses_it_after_detach() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        grant(&s, &admin, &id, "allow").await;
        let role = made(&s, &admin, "/roles", json!({"name": "Lead"})).await;
        let person = json!({"email": EMAIL, "password": PASSWORD, "roles": [role]});
        made(&s, &admin, "/users", person).await;
        let member = token(&s, EMAIL, PASSWORD).await;
        let link = format!("/roles/{role}/access-policies/{id}");
        assert_eq!(reads(&s, &member).await, 403);
        for (method, answers, then) in [
            ("PUT", 200, 200),
            ("DELETE", 204, 403),
            ("PUT", 200, 200),
            ("PUT", 200, 200),
            ("DELETE", 204, 403),
        ] {
            let (st, body) = status(&s, (method, &link), &admin, Value::Null).await;
            assert_eq!(st, answers, "{method}: {body}");
            assert_eq!(reads(&s, &member).await, then, "after {method}");
        }
    })
    .await;
}

/// The policy refuses what another one allows: deleted, it would let the member in.
#[tokio::test]
async fn a_policy_in_use_cannot_be_deleted() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        grant(&s, &admin, &id, "deny").await;
        let open = made(&s, &admin, "/access-policies", json!({"name": "Open"})).await;
        grant(&s, &admin, &open, "allow").await;
        let role = made(&s, &admin, "/roles", json!({"name": "Lead"})).await;
        let deputy = made(&s, &admin, "/roles", json!({"name": "Deputy"})).await;
        let person = json!({"email": EMAIL, "password": PASSWORD, "roles": [role]});
        made(&s, &admin, "/users", person).await;
        let member = token(&s, EMAIL, PASSWORD).await;
        for (role, policy) in [(&role, &open), (&role, &id), (&deputy, &id)] {
            let link = format!("/roles/{role}/access-policies/{policy}");
            let (st, body) = status(&s, ("PUT", &link), &admin, Value::Null).await;
            assert_eq!(st, 200, "{body}");
        }
        let one = format!("/access-policies/{id}");
        let (st, body) = status(&s, ("DELETE", &one), &admin, Value::Null).await;
        assert_eq!(
            (st, &body["code"]),
            (409, &json!("STATE_CONFLICT")),
            "{body}"
        );
        let said = body["detail"].as_str().unwrap_or_default();
        assert!(said.contains("\"Deputy\", \"Lead\""), "{body}");
        assert_eq!(reads(&s, &member).await, 403, "the deny still counts");
        // Once it is detached from the one role and the other role is gone, nothing holds it any more.
        let link = format!("/roles/{role}/access-policies/{id}");
        for (uri, expected) in [
            (link.as_str(), 204),
            (&one, 409),
            (&format!("/roles/{deputy}"), 204),
            (&one, 204),
            (&one, 404),
        ] {
            let (st, body) = status(&s, ("DELETE", uri), &admin, Value::Null).await;
            assert_eq!(st, expected, "{uri}: {body}");
        }
    })
    .await;
}
