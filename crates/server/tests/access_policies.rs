//! Access policies (issue #1118), through the real router and PostgreSQL: a named set of permissions that is a row of the roles
//! table, but never a role. It is reached at `/access-policies` only; that nobody can hold it is in
//! `access_policy_members.rs`.
//!
//! Closest existing tests: `roles_keep_the_stored_order_unless_a_sort_is_asked_for` in `role_list_order.rs` (the role list) and
//! `a_person_without_grants_reads_what_the_public_reads` in `public_role.rs` (what a role gives). They cannot be extended: both are
//! about roles, and these tests are about an object no role route may show.

mod common;

use common::{access_token, send, Answer, Services};
use headla_core::{is_uuid, Caller};
use headla_testkit::{with_env, Env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

const PATH: &str = "/access-policies";

/// The services of `env`, the administrator's token and the id of a policy "Reviewing" the administrator made.
async fn start(env: &Env) -> (Services, String, String) {
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
    let id = made(&s, &admin, "Reviewing").await;
    (s, admin, id)
}

/// A policy named `name`, made through the API; its id.
async fn made(s: &Services, admin: &str, name: &str) -> String {
    let body = json!({"name": name, "description": "Reads the drafts"});
    let a = send(s, "POST", PATH, Some(admin), body).await;
    assert_eq!(a.status, 200, "{}", a.body);
    a.body["data"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// GET, PATCH and DELETE of `path`.
async fn each(s: &Services, who: &str, path: &str) -> [Answer; 3] {
    let rename = json!({"name": "Taken over"});
    [
        send(s, "GET", path, Some(who), Value::Null).await,
        send(s, "PATCH", path, Some(who), rename).await,
        send(s, "DELETE", path, Some(who), Value::Null).await,
    ]
}

/// The names `GET path` lists.
async fn names(s: &Services, admin: &str, path: &str) -> Vec<String> {
    let a = send(s, "GET", path, Some(admin), Value::Null).await;
    assert_eq!(a.status, 200, "{path}: {}", a.body);
    let list = a.body["data"].as_array().cloned().unwrap_or_default();
    list.iter()
        .filter_map(|r| r["name"].as_str().map(String::from))
        .collect()
}

#[tokio::test]
async fn a_policy_is_made_listed_changed_and_removed() {
    with_env(true, |env| async move {
        let (s, admin, id) = start(&env).await;
        assert!(is_uuid(&id), "{id}");
        made(&s, &admin, "  Archiving ").await;
        assert_eq!(names(&s, &admin, PATH).await, ["Archiving", "Reviewing"]);
        let one = format!("{PATH}/{id}");
        let read = send(&s, "GET", &one, Some(&admin), Value::Null).await;
        let whole = json!({"id": id, "name": "Reviewing", "description": "Reads the drafts", "roles": []});
        assert_eq!((read.status, &read.body["data"]), (200, &whole));
        let to = json!({"description": "Reads and comments"});
        let changed = send(&s, "PATCH", &one, Some(&admin), to).await;
        let whole = json!({"id": id, "name": "Reviewing", "description": "Reads and comments", "roles": []});
        assert_eq!((changed.status, &changed.body["data"]), (200, &whole));
        let read = send(&s, "GET", &one, Some(&admin), Value::Null).await;
        assert_eq!(read.body["data"], whole, "the change is saved");
        for blank in [
            json!({"name": " "}),
            json!({"name": "", "description": "x"}),
            json!({"name": "x".repeat(101)}),
        ] {
            let a = send(&s, "PATCH", &one, Some(&admin), blank.clone()).await;
            let b = send(&s, "POST", PATH, Some(&admin), blank).await;
            assert_eq!((a.status, b.status), (400, 400), "{} {}", a.body, b.body);
        }
        let gone = send(&s, "DELETE", &one, Some(&admin), Value::Null).await;
        assert_eq!(gone.status, 204, "{}", gone.body);
        for a in each(&s, &admin, &one).await {
            assert_eq!(a.status, 404, "{}", a.body);
        }
        assert_eq!(names(&s, &admin, PATH).await, ["Archiving"]);
    })
    .await;
}

#[tokio::test]
async fn a_policy_never_appears_in_the_list_of_roles() {
    with_env(true, |env| async move {
        let (s, admin, _) = start(&env).await;
        assert_eq!(
            names(&s, &admin, "/roles").await,
            [
                "Administrator",
                "Anonymous",
                "Author",
                "Editor",
                "Signed in"
            ]
        );
        assert_eq!(names(&s, &admin, PATH).await, ["Reviewing"], "no role here");
    })
    .await;
}

#[tokio::test]
async fn a_policy_id_is_not_found_on_the_role_routes() {
    with_env(true, |env| async move {
        let (s, admin, id) = start(&env).await;
        for a in each(&s, &admin, &format!("/roles/{id}")).await {
            assert_eq!(a.status, 404, "{}", a.body);
            assert_eq!(a.body["code"], "RESOURCE_NOT_FOUND");
        }
        // Without the privileges on the roles the answer does not tell that there is no such role.
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        for a in each(&s, &editor, &format!("/roles/{id}")).await {
            assert_eq!(a.status, 403, "{}", a.body);
        }
        assert_eq!(names(&s, &admin, PATH).await, ["Reviewing"], "untouched");
    })
    .await;
}

#[tokio::test]
async fn a_role_id_is_not_found_on_the_policy_routes() {
    with_env(true, |env| async move {
        let (s, admin, _) = start(&env).await;
        let before = names(&s, &admin, "/roles").await;
        let editor = send(&s, "GET", "/roles/editor", Some(&admin), Value::Null).await;
        let id = editor.body["data"]["id"].as_str().unwrap_or_default();
        for reference in [id, "editor"] {
            for a in each(&s, &admin, &format!("{PATH}/{reference}")).await {
                assert_eq!(a.status, 404, "{reference}: {}", a.body);
            }
        }
        assert_eq!(names(&s, &admin, "/roles").await, before, "untouched");
    })
    .await;
}

#[tokio::test]
async fn a_policy_and_a_role_cannot_share_a_name() {
    with_env(true, |env| async move {
        let (s, admin, id) = start(&env).await;
        let other = format!("{PATH}/{}", made(&s, &admin, "Archiving").await);
        for (method, uri, name) in [
            ("POST", PATH, "Editor"),
            ("POST", PATH, "editor"),
            ("POST", PATH, "reviewing"),
            ("POST", "/roles", "Reviewing"),
            ("POST", "/roles", "reviewing"),
            ("PATCH", "/roles/editor", "Reviewing"),
            ("PATCH", "/roles/editor", " reviewing "),
            ("PATCH", "/roles/editor", "AUTHOR"),
            ("PATCH", other.as_str(), "Editor"),
            ("PATCH", other.as_str(), "REVIEWING"),
        ] {
            let a = send(&s, method, uri, Some(&admin), json!({"name": name})).await;
            assert_eq!(a.status, 409, "{method} {uri} {name}: {}", a.body);
        }
        // Its own name in another case is no clash.
        let policy = format!("{PATH}/{id}");
        for (uri, name) in [(policy.as_str(), "REVIEWING"), ("/roles/editor", "EDITOR")] {
            let own = send(&s, "PATCH", uri, Some(&admin), json!({"name": name})).await;
            assert_eq!(own.status, 200, "{uri}: {}", own.body);
            assert_eq!(own.body["data"]["name"], name);
        }
    })
    .await;
}

/// The statuses of list, make, read, change and remove, in that order, for the person `who`.
async fn statuses(s: &Services, who: Option<&str>, id: &str) -> Vec<u16> {
    let one = format!("{PATH}/{id}");
    let mut out = vec![];
    for (method, uri, body) in [
        ("GET", PATH, Value::Null),
        ("POST", PATH, json!({"name": "Another"})),
        ("GET", one.as_str(), Value::Null),
        ("PATCH", one.as_str(), json!({"description": "changed"})),
        ("DELETE", one.as_str(), Value::Null),
    ] {
        out.push(send(s, method, uri, who, body).await.status);
    }
    out
}

/// Each route asks for its own privilege on `headla:roles`: with one of them, only its routes answer.
#[tokio::test]
async fn without_the_roles_privilege_it_is_403() {
    with_env(true, |env| async move {
        let (s, _, id) = start(&env).await;
        let sys = Caller::system(None);
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        assert_eq!(statuses(&s, None, &id).await, [403; 5], "a visitor");
        assert_eq!(statuses(&s, Some(&editor), &id).await, [403; 5]);
        for (privilege, expected) in [
            ("select", [200, 403, 200, 403, 403]),
            ("insert", [403, 200, 403, 403, 403]),
            ("update", [403, 403, 403, 200, 403]),
            ("delete", [403, 403, 403, 403, 204]),
        ] {
            let set = |effect| {
                s.roles
                    .set_grant("editor", "headla:roles", privilege, effect, None, &sys)
            };
            assert!(set(Some("allow")).await.is_ok());
            assert_eq!(
                statuses(&s, Some(&editor), &id).await,
                expected,
                "{privilege}"
            );
            assert!(set(None).await.is_ok());
        }
    })
    .await;
}

#[tokio::test]
async fn the_changes_are_in_the_activity_log() {
    with_env(true, |env| async move {
        let (s, admin, id) = start(&env).await;
        for a in each(&s, &admin, &format!("{PATH}/{id}")).await {
            assert!(a.status < 300, "{}", a.body);
        }
        let uri = "/activity?collection=access_policies&sort=id";
        let log = send(&s, "GET", uri, Some(&admin), Value::Null).await;
        let list = log.body["data"].as_array().cloned().unwrap_or_default();
        let actions: Vec<_> = list.iter().map(|e| (&e["action"], &e["item"])).collect();
        let item = json!(id);
        let expected = [json!("create"), json!("update"), json!("delete")];
        assert_eq!(
            actions,
            expected.iter().map(|a| (a, &item)).collect::<Vec<_>>()
        );
    })
    .await;
}
