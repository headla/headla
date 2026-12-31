//! `PUT` and `DELETE /roles/{id}/access-policies/{policy}` (issue #1368), through the real router and PostgreSQL: a policy is attached to
//! a role and detached from it, and a policy that is attached to a role cannot be deleted.
//!
//! Closest existing tests: those of `access_policies.rs` (a policy on its own; with these it would pass the 300-line limit) and
//! `detaching_takes_effect_on_the_next_request` in `crates/services/tests/rls/attached_policies.rs`, which plants the links with SQL. No
//! test of either sends these two requests.

mod common;

use common::policies::with_policy;
use common::{access_token, send, Answer, Services};
use headla_core::Caller;
use headla_testkit::{with_env, EDITOR_PW};
use serde_json::{json, Value};

/// The route of the policy `policy` at the role `role`.
fn link(role: &str, policy: &str) -> String {
    format!("/roles/{role}/access-policies/{policy}")
}

/// One request without a body.
async fn ask(s: &Services, method: &str, uri: &str, who: &str) -> Answer {
    send(s, method, uri, Some(who), Value::Null).await
}

/// The member `key` of what `GET path` answers.
async fn shown(s: &Services, admin: &str, path: &str, key: &str) -> Value {
    let a = ask(s, "GET", path, admin).await;
    assert_eq!(a.status, 200, "{path}: {}", a.body);
    a.body["data"][key].clone()
}

/// The id of the new role "Lead", which has no grant.
async fn lead(s: &Services, admin: &str) -> String {
    let made = send(s, "POST", "/roles", Some(admin), json!({"name": "Lead"})).await;
    assert_eq!(made.body["data"]["access_policies"], json!([]));
    let id = made.body["data"]["id"].as_str();
    id.unwrap_or_else(|| panic!("{}", made.body)).to_string()
}

#[tokio::test]
async fn attach_and_detach_can_be_repeated() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let role = lead(&s, &admin).await;
        for again in [false, true] {
            let a = ask(&s, "PUT", &link(&role, &id), &admin).await;
            let answered = (a.status, &a.body["data"]["access_policies"]);
            assert_eq!(answered, (200, &json!([id])), "again: {again} {}", a.body);
            assert_eq!(a.body["data"]["id"], json!(role));
        }
        for again in [false, true] {
            let a = ask(&s, "DELETE", &link(&role, &id), &admin).await;
            assert_eq!(a.status, 204, "again: {again} {}", a.body);
            let left = shown(&s, &admin, &format!("/roles/{role}"), "access_policies").await;
            assert_eq!(left, json!([]));
        }
    })
    .await;
}

#[tokio::test]
async fn the_role_answer_lists_its_policies_and_the_policy_its_roles() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let role = lead(&s, &admin).await;
        let body = json!({"name": "Archiving"});
        let other = send(&s, "POST", "/access-policies", Some(&admin), body).await;
        assert_eq!(other.body["data"]["roles"], json!([]), "a new policy");
        let other = other.body["data"]["id"].as_str().unwrap_or("").to_string();
        // A role is named by its key too.
        let editor = shown(&s, &admin, "/roles/editor", "id").await;
        for (role, policy) in [(role.as_str(), &id), (&role, &other), ("editor", &id)] {
            let a = ask(&s, "PUT", &link(role, policy), &admin).await;
            assert_eq!(a.status, 200, "{}", a.body);
        }
        let sorted = |mut ids: Vec<Value>| {
            ids.sort_by_key(Value::to_string);
            Value::from(ids)
        };
        let both = sorted(vec![json!(id), json!(other)]);
        let holders = sorted(vec![json!(role), editor.clone()]);
        let one = format!("/roles/{role}");
        assert_eq!(shown(&s, &admin, &one, "access_policies").await, both);
        let policy = format!("/access-policies/{id}");
        assert_eq!(shown(&s, &admin, &policy, "roles").await, holders);
        // A change and the lists show them as well.
        let words = json!({"description": "x"});
        let changed = send(&s, "PATCH", &one, Some(&admin), words.clone()).await;
        assert_eq!(changed.body["data"]["access_policies"], both);
        let changed = send(&s, "PATCH", &policy, Some(&admin), words).await;
        assert_eq!(changed.body["data"]["roles"], holders);
        for (path, of, key, expected) in [
            ("/roles", json!(role), "access_policies", &both),
            ("/roles", editor, "access_policies", &json!([id])),
            ("/access-policies", json!(id), "roles", &holders),
            ("/access-policies", json!(other), "roles", &json!([role])),
        ] {
            let list = ask(&s, "GET", path, &admin).await.body["data"].clone();
            let list = list.as_array().cloned().unwrap_or_default();
            assert!(list.iter().all(|e| e[key].is_array()), "always present");
            let entry = list.iter().find(|e| e["id"] == of);
            assert_eq!(entry.map(|e| &e[key]), Some(expected), "{path} {of}");
        }
    })
    .await;
}

#[tokio::test]
async fn attach_to_public_signed_in_or_administrator_is_refused() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        for (role, says) in [
            ("anon", "public role"),
            ("authenticated", "signed-in role"),
            ("administrator", "Administrator role"),
        ] {
            for method in ["PUT", "DELETE"] {
                let a = ask(&s, method, &link(role, &id), &admin).await;
                assert_eq!(a.status, 422, "{method} {role}: {}", a.body);
                assert_eq!(a.body["errors"][0]["field"], "access_policies");
                let said = a.body["errors"][0]["message"].as_str().unwrap_or("");
                assert!(said.contains(says), "{said:?} does not say {says:?}");
            }
            let path = format!("/roles/{role}");
            let left = shown(&s, &admin, &path, "access_policies").await;
            assert_eq!(left, json!([]), "{role}");
        }
        let policy = format!("/access-policies/{id}");
        assert_eq!(shown(&s, &admin, &policy, "roles").await, json!([]));
    })
    .await;
}

/// Neither a role in the place of a policy nor a policy in the place of a role, nor something that does not exist.
#[tokio::test]
async fn a_role_id_in_the_policy_place_is_not_found() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let role = lead(&s, &admin).await;
        let nobody = "018f0000-0000-4000-8000-000000001368";
        let root = shown(&s, &admin, "/roles/administrator", "id").await;
        let root = root.as_str().unwrap_or_default();
        for (role, policy) in [
            (role.as_str(), root),
            (&role, "editor"),
            (&role, &role),
            (&role, nobody),
            (&role, "Reviewing"),
            (nobody, &id),
            (&id, &id),
        ] {
            for method in ["PUT", "DELETE"] {
                let a = ask(&s, method, &link(role, policy), &admin).await;
                let answered = (a.status, &a.body["code"]);
                let missing = (404, &json!("RESOURCE_NOT_FOUND"));
                assert_eq!(answered, missing, "{method} {role} {policy}");
            }
        }
        let links = sqlx::query_scalar("SELECT count(*) FROM headla_role_policies");
        let links: i64 = links.fetch_one(&env.db.pool).await.unwrap();
        assert_eq!(links, 0);
    })
    .await;
}

/// Both ask for `update` on `headla:roles`, the right a grant needs, and before they tell whether anything exists.
#[tokio::test]
async fn without_the_roles_privilege_it_is_403() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let role = lead(&s, &admin).await;
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let sys = Caller::system(None);
        for (privilege, expected) in [
            (None, [403, 403, 403]),
            (Some("select"), [403, 403, 403]),
            (Some("insert"), [403, 403, 403]),
            (Some("delete"), [403, 403, 403]),
            (Some("update"), [200, 204, 404]),
        ] {
            if let Some(privilege) = privilege {
                let set = s.roles.set_grant(
                    "editor",
                    "headla:roles",
                    privilege,
                    Some("allow"),
                    None,
                    &sys,
                );
                assert!(set.await.is_ok());
            }
            let mut got = vec![];
            for (method, policy) in [("PUT", id.as_str()), ("DELETE", &id), ("PUT", "ghost")] {
                got.push(ask(&s, method, &link(&role, policy), &editor).await.status);
            }
            assert_eq!(got, expected, "{privilege:?}");
        }
        let visitor = send(&s, "PUT", &link(&role, &id), None, Value::Null).await;
        assert_eq!(visitor.status, 403, "{}", visitor.body);
    })
    .await;
}

#[tokio::test]
async fn attach_and_detach_are_in_the_activity_log() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let role = lead(&s, &admin).await;
        // Repeated: a request that changes nothing is no entry.
        for method in ["PUT", "PUT", "DELETE", "DELETE"] {
            let a = ask(&s, method, &link(&role, &id), &admin).await;
            assert!(a.status < 300, "{}", a.body);
        }
        let log = ask(&s, "GET", "/activity?collection=roles&sort=id", &admin).await;
        let list = log.body["data"].as_array().cloned().unwrap_or_default();
        let of_role = list.iter().filter(|e| e["item"] == json!(role)).skip(1);
        let values: Vec<_> = of_role
            .map(|e| (&e["action"], &e["before"], &e["after"]))
            .collect();
        let policy = json!({"access_policy": {"id": id, "name": "Reviewing"}});
        let update = json!("update");
        assert_eq!(
            values,
            [
                (&update, &Value::Null, &policy),
                (&update, &policy, &Value::Null)
            ]
        );
    })
    .await;
}
