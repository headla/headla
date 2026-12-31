//! Grants and row rules of an access policy (issue #1182), through the real router and PostgreSQL: `/permissions` and `/policies` take
//! the id of a policy where they take a role. That a policy nobody has changes nobody's access is in
//! `crates/services/tests/permissions_recorded/policies.rs`.
//!
//! Closest existing tests: those of `access_policies.rs`, which is about the policies themselves and would pass the 300-line limit with
//! these, and `the_public_role_cannot_hold_a_deny` in `public_role.rs`, which is about the public role.

mod common;

use common::policies::with_policy;
use common::{access_token, send, Services};
use headla_core::{is_uuid, Caller};
use headla_testkit::{with_env, EDITOR_PW};
use serde_json::{json, Value};

/// What `who` gets from `GET path`: the entries of the list.
async fn list(s: &Services, who: &str, path: &str) -> Vec<Value> {
    let a = send(s, "GET", path, Some(who), Value::Null).await;
    assert_eq!(a.status, 200, "{path}: {}", a.body);
    a.body["data"].as_array().cloned().unwrap_or_default()
}

/// The entry `POST path` saved.
async fn saved(s: &Services, admin: &str, path: &str, body: &Value) -> Value {
    let a = send(s, "POST", path, Some(admin), body.clone()).await;
    assert_eq!(a.status, 200, "{path} {body}: {}", a.body);
    a.body["data"].clone()
}

fn grant(role: &str, privilege: &str, effect: &str) -> Value {
    json!({"role": role, "collection": "articles", "privilege": privilege, "effect": effect})
}

fn rule(role: &str) -> Value {
    json!({"role": role, "collection": "articles", "privilege": "select", "name": "drafts",
        "using": {"status": {"_eq": "draft"}}})
}

#[tokio::test]
async fn a_grant_on_a_policy_is_saved_and_listed() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let before = list(&s, &admin, "/permissions").await.len();
        let mut body = grant(&id, "select", "allow");
        body["columns"] = json!(["title"]);
        let first = saved(&s, &admin, "/permissions", &body).await;
        assert_eq!(
            (&first["role"], &first["columns"]),
            (&json!(id), &json!(["title"]))
        );
        let area = json!({"role": id, "collection": "headla:users", "privilege": "select"});
        let second = saved(&s, &admin, "/permissions", &area).await;
        let of_policy = format!("/permissions?role={id}");
        assert_eq!(list(&s, &admin, &of_policy).await, [first.clone(), second]);
        assert_eq!(list(&s, &admin, "/permissions").await.len(), before + 2);
        // The same list for a role, by its key; a name that is nobody's lists nothing.
        let editors = list(&s, &admin, "/permissions?role=editor").await;
        let role = &editors[0]["role"];
        assert!(role != "editor" && editors.iter().all(|g| &g["role"] == role));
        assert_eq!(
            list(&s, &admin, "/permissions?role=ghost").await,
            [Value::Null; 0]
        );
        // Someone who manages no roles is not told what a policy holds.
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        assert_eq!(list(&s, &editor, &of_policy).await, [Value::Null; 0]);
        let one = format!("/permissions/{}", first["id"]);
        let gone = send(&s, "DELETE", &one, Some(&admin), Value::Null).await;
        assert_eq!(gone.status, 204, "{}", gone.body);
        assert_eq!(list(&s, &admin, &of_policy).await.len(), 1);
    })
    .await;
}

#[tokio::test]
async fn a_row_rule_on_a_policy_is_saved_and_listed() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let made = saved(&s, &admin, "/policies", &rule(&id)).await;
        assert_eq!(
            (&made["role"], &made["using"]),
            (&json!(id), &rule(&id)["using"])
        );
        let of_policy = format!("/policies?role={id}");
        assert_eq!(
            list(&s, &admin, &of_policy).await,
            std::slice::from_ref(&made)
        );
        let one = format!("/policies/{}", made["id"]);
        let renamed = send(&s, "PATCH", &one, Some(&admin), json!({"name": "mine"})).await;
        assert_eq!(
            (&renamed.body["data"]["role"], &renamed.body["data"]["name"]),
            (&json!(id), &json!("mine"))
        );
        let moved = send(&s, "PATCH", &one, Some(&admin), json!({"role": "editor"})).await;
        assert_eq!(moved.status, 200, "{}", moved.body);
        assert_eq!(list(&s, &admin, &of_policy).await, [Value::Null; 0]);
        let editors = list(&s, &admin, "/policies?role=editor").await;
        assert!(editors.iter().any(|p| p["id"] == made["id"]), "{editors:?}");
        let back = send(&s, "PATCH", &one, Some(&admin), json!({"role": id})).await;
        assert_eq!(back.body["data"]["role"], json!(id));
        let gone = send(&s, "DELETE", &one, Some(&admin), Value::Null).await;
        assert_eq!(gone.status, 204, "{}", gone.body);
        assert_eq!(list(&s, &admin, &of_policy).await, [Value::Null; 0]);
    })
    .await;
}

#[tokio::test]
async fn a_policy_may_hold_a_deny() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let denied = saved(&s, &admin, "/permissions", &grant(&id, "delete", "deny")).await;
        assert_eq!(
            (&denied["role"], &denied["effect"]),
            (&json!(id), &json!("deny"))
        );
    })
    .await;
}

/// Neither a UUID of nothing, nor the name of a policy (it is named by its id only), nor the id of a policy that is gone.
#[tokio::test]
async fn an_unknown_holder_is_refused() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let sys = Caller::system(None);
        let gone = s.roles.create_access_policy("Gone", "", &sys).await;
        let gone = gone.unwrap_or_else(|e| panic!("{e:?}")).policy.id;
        assert_eq!(s.roles.delete_access_policy(&gone, &sys).await, Ok(()));
        assert!(is_uuid(&id) && is_uuid(&gone));
        let nobody = "018f0000-0000-4000-8000-000000001182";
        for unknown in [nobody, "Reviewing", gone.as_str(), "ghost", ""] {
            for (path, body) in [
                ("/permissions", grant(unknown, "select", "allow")),
                ("/policies", rule(unknown)),
            ] {
                let a = send(&s, "POST", path, Some(&admin), body).await;
                let refused = (a.status, &a.body["code"]);
                assert_eq!(
                    refused,
                    (400, &json!("INVALID_BODY")),
                    "{path} {unknown}: {}",
                    a.body
                );
            }
        }
        assert_eq!(
            list(&s, &admin, &format!("/permissions?role={id}")).await,
            [Value::Null; 0]
        );
    })
    .await;
}

/// #1301: `GET /model/export` names the access policies, so every exported grant belongs to an exported role or policy. Closest existing
/// test: `a_grant_on_a_policy_is_saved_and_listed` above, which already sets up a policy with grants; it checks `/permissions`, not the export.
#[tokio::test]
async fn an_exported_grant_belongs_to_an_exported_role_or_policy() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        saved(&s, &admin, "/permissions", &grant(&id, "select", "allow")).await;
        let a = send(&s, "GET", "/model/export", Some(&admin), Value::Null).await;
        assert_eq!(a.status, 200, "{}", a.body);
        let ids = |key: &str| -> Vec<Value> {
            let list = a.body["data"][key].as_array().cloned().unwrap_or_default();
            list.iter().map(|e| e["id"].clone()).collect()
        };
        let (holders, grants) = (
            [ids("roles"), ids("access_policies")].concat(),
            &a.body["data"]["grants"],
        );
        let grants = grants.as_array().cloned().unwrap_or_default();
        assert!(
            grants.iter().any(|g| g["role"] == json!(id)),
            "the plant is exported"
        );
        for g in &grants {
            assert!(holders.contains(&g["role"]), "no holder for {g}");
        }
        let policy = a.body["data"]["access_policies"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let ours = policy.iter().find(|p| p["id"] == json!(id));
        assert_eq!(ours.map(|p| &p["name"]), Some(&json!("Reviewing")));
        // Someone who reads the schema but manages no roles gets no policies, as for roles.
        let read = json!({"role": "editor", "collection": "headla:schema", "privilege": "select"});
        saved(&s, &admin, "/permissions", &read).await;
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let e = send(&s, "GET", "/model/export", Some(&editor), Value::Null).await;
        assert_eq!(e.body["data"]["access_policies"], json!([]), "{}", e.body);
    })
    .await;
}
