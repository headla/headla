//! `PUT` and `DELETE /roles/{id}/access-policies/{policy}` (issue #1368) through the router of this crate.
//!
//! The closest tests are those of `crates/server/tests/access_policy_attach.rs`, which prove the rules through the whole app. They cannot
//! be extended for this: the merge gate's mutation run runs only the tests of the crate it changes, so `headla-api` needs its own.

mod common;

use headla_testkit::with_env;
use serde_json::{json, Value};

#[tokio::test]
async fn a_policy_is_attached_and_detached_and_both_answers_show_it() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let call = |method: &'static str, path: String, body: Value| {
            let (app, admin) = (&app, &admin);
            let body = if body.is_null() {
                String::new()
            } else {
                body.to_string()
            };
            async move { common::send(app, method, &path, Some(admin), &body).await }
        };
        let name = json!({"name": "Reviewing", "description": "Reads the drafts"});
        let (_, made) = call("POST", "/access-policies".into(), name).await;
        let id = made["data"]["id"].as_str().expect("an id").to_string();
        let one = format!("/access-policies/{id}");
        let link = format!("/roles/author/access-policies/{id}");
        let (st, role) = call("PUT", link.clone(), Value::Null).await;
        let role = &role["data"];
        assert_eq!((st, &role["access_policies"]), (200, &json!([id])));
        assert_eq!(role["key"], "author");
        let (_, policy) = call("GET", one.clone(), Value::Null).await;
        let whole = json!({"id": id, "name": "Reviewing", "description": "Reads the drafts", "roles": [role["id"]]});
        assert_eq!(policy["data"], whole);
        assert_eq!(call("DELETE", one.clone(), Value::Null).await.0, 409);
        assert_eq!(call("DELETE", link, Value::Null).await.0, 204);
        let (_, policy) = call("GET", one.clone(), Value::Null).await;
        assert_eq!(policy["data"]["roles"], json!([]));
        assert_eq!(call("DELETE", one, Value::Null).await.0, 204);
    })
    .await;
}
