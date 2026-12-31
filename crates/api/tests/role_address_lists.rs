//! The address list of a role, set through `POST /roles` and `PATCH /roles/{id}` (issue #1272).
//!
//! New file: the closest tests are in `crates/server/tests/role_addresses.rs`, which plant a list with SQL and prove who it refuses.
//! They cannot be extended: that file is about the refusal, and the merge gate's mutation run (#521) runs only the tests of the crate
//! it changes, so the handlers of `headla-api` need a test in `headla-api` that reaches them.

mod common;

use axum::extract::ConnectInfo;
use common::Answer;
use headla_testkit::http::request;
use headla_testkit::{with_env, Env, ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::net::SocketAddr;

/// Where the administrator sits.
const HERE: &str = "203.0.113.7:4000";
const ELSEWHERE: &str = "198.51.100.7:4000";
const ROLE: &str = "/roles/author";

/// The API, with the access tokens of the demo administrator and the demo author.
struct Rig {
    app: axum::Router,
    admin: String,
    author: String,
}

async fn rig(env: &Env) -> Rig {
    let app = common::app(env);
    let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
    let author = common::sign_in(&app, "author@example.com", AUTHOR_PW).await;
    Rig { app, admin, author }
}

impl Rig {
    /// `method path` with `body` as the person of `token`, from the address `peer`.
    async fn call(&self, peer: &str, route: (&str, &str), token: &str, body: Value) -> Answer {
        let text = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let mut req = request(route.0, route.1, Some(token), &text);
        let peer: SocketAddr = peer.parse().unwrap();
        req.extensions_mut().insert(ConnectInfo(peer));
        common::exchange(&self.app, req).await
    }

    /// The same as the administrator from [`HERE`]; the `data` of the answer, which has to be a success.
    async fn admin(&self, method: &str, path: &str, body: Value) -> Value {
        let a = self.call(HERE, (method, path), &self.admin, body).await;
        assert_eq!(a.status, 200, "{method} {path}: {}", a.body);
        a.body["data"].clone()
    }

    /// Save `list` for the role at `path`, as the administrator from [`HERE`].
    async fn save(&self, path: &str, list: Value) -> Answer {
        let body = json!({ "ip_allow": list });
        self.call(HERE, ("PATCH", path), &self.admin, body).await
    }

    /// The status of a read of the articles by the author from `peer`.
    async fn author_reads(&self, peer: &str) -> u16 {
        let route = ("GET", "/items/articles");
        self.call(peer, route, &self.author, Value::Null)
            .await
            .status
    }
}

/// The sentence of a 400 about `ip_allow`.
fn refusal(a: &Answer) -> String {
    let error = &a.body["errors"][0];
    assert_eq!(
        (a.status, &error["field"]),
        (400, &json!("ip_allow")),
        "{}",
        a.body
    );
    error["message"].as_str().unwrap_or_default().to_string()
}

#[tokio::test]
async fn a_list_is_saved_in_normal_form_and_shown() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        assert_eq!(
            rig.admin("GET", ROLE, Value::Null).await["ip_allow"],
            json!([])
        );
        let given = json!([
            "203.0.113.7",
            " 198.51.100.9/24 ",
            "2001:DB8::1/32",
            "203.0.113.7/32"
        ]);
        let normal = json!(["203.0.113.7/32", "198.51.100.0/24", "2001:db8::/32"]);
        let saved = rig.admin("PATCH", ROLE, json!({ "ip_allow": given })).await;
        assert_eq!(saved["ip_allow"], normal, "the answer of the change");
        // A change that does not name the list, or names it with null, leaves it.
        for body in [json!({"description": "x"}), json!({"ip_allow": null})] {
            assert_eq!(rig.admin("PATCH", ROLE, body).await["ip_allow"], normal);
        }
        let all = rig.admin("GET", "/roles", Value::Null).await;
        let all = all.as_array().unwrap();
        assert!(all.iter().all(|r| r["ip_allow"].is_array()), "{all:?}");
        let new = json!({"name": "Shift", "ip_allow": ["203.0.113.9/24"]});
        let made = rig.admin("POST", "/roles", new).await;
        assert_eq!(made["ip_allow"], json!(["203.0.113.0/24"]));
        let plain = rig.admin("POST", "/roles", json!({"name": "Plain"})).await;
        assert_eq!(plain["ip_allow"], json!([]));
    })
    .await;
}

#[tokio::test]
async fn a_bad_entry_is_refused_and_named() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let bad = json!(["203.0.113.0/24", "the office"]);
        let said = refusal(&rig.save(ROLE, bad.clone()).await);
        assert!(said.contains("\"the office\""), "{said}");
        let new = json!({"name": "Shift", "ip_allow": bad});
        let route = ("POST", "/roles");
        let made = rig.call(HERE, route, &rig.admin, new).await;
        assert!(refusal(&made).contains("\"the office\""));
        for wrong in [json!("203.0.113.0/24"), json!([7]), json!({})] {
            let said = refusal(&rig.save(ROLE, wrong.clone()).await);
            assert!(said.contains("list"), "{said}");
            // A new role is refused in the same words (issue #1387).
            let new = json!({"name": "Shift", "ip_allow": wrong});
            let made = rig.call(HERE, route, &rig.admin, new).await;
            assert_eq!(refusal(&made), said);
        }
        // So is any other value of the wrong type (issue #1461).
        for field in ["name", "description", "based_on", "admin_access"] {
            let mut body = json!({"name": "Shift"});
            body[field] = json!(7);
            let made = rig.call(HERE, route, &rig.admin, body.clone()).await;
            let changed = rig.call(HERE, ("PATCH", ROLE), &rig.admin, body).await;
            assert_eq!((made.status, changed.status), (400, 400), "{field}");
            assert_eq!(made.body["errors"][0]["field"], json!(field));
            assert_eq!(made.body["errors"], changed.body["errors"]);
        }
        assert_eq!(
            rig.admin("GET", ROLE, Value::Null).await["ip_allow"],
            json!([])
        );
        let all = rig.admin("GET", "/roles", Value::Null).await;
        assert!(!all.to_string().contains("Shift"), "no role was made");
    })
    .await;
}

#[tokio::test]
async fn a_list_that_locks_out_the_caller_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let administrator = "/roles/administrator";
        let said = refusal(&rig.save(administrator, json!(["198.51.100.0/24"])).await);
        assert!(said.contains("you hold this role"), "{said}");
        let holds = json!(["198.51.100.0/24", "203.0.113.0/24"]);
        assert_eq!(rig.save(administrator, holds).await.status, 200);
        // The refusal kept the administrator in; the list they saved now holds for them too.
        let read = |peer| rig.call(peer, ("GET", ROLE), &rig.admin, Value::Null);
        assert_eq!(read(HERE).await.status, 200);
        assert_eq!(read("192.0.2.1:4000").await.status, 403);
        // The list of a base binds the members too (issue #1387): the author may change roles, and gives their own role such a base.
        let office = json!({"name": "Office", "ip_allow": ["198.51.100.0/24"]});
        let office = rig.admin("POST", "/roles", office).await["id"].clone();
        let grant = json!({"role": "author", "collection": "headla:roles", "privilege": "update"});
        rig.admin("POST", "/permissions", grant).await;
        let base = json!({ "based_on": office });
        let give = |peer| rig.call(peer, ("PATCH", ROLE), &rig.author, base.clone());
        let refused = give(HERE).await;
        let field = &refused.body["errors"][0]["field"];
        assert_eq!((refused.status, field), (400, &json!("based_on")));
        assert_eq!(rig.author_reads(HERE).await, 200, "still let in");
        assert_eq!(give(ELSEWHERE).await.status, 200);
        assert_eq!(rig.author_reads(HERE).await, 403);
    })
    .await;
}

#[tokio::test]
async fn a_caller_who_does_not_hold_the_role_may_save_any_valid_list() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let saved = rig.save(ROLE, json!(["198.51.100.0/24"])).await;
        assert_eq!(saved.status, 200, "{}", saved.body);
        assert_eq!(rig.author_reads(ELSEWHERE).await, 200);
        assert_eq!(rig.author_reads(HERE).await, 403);
    })
    .await;
}

#[tokio::test]
async fn an_empty_list_clears_it_and_members_get_in_from_anywhere_again() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        rig.save(ROLE, json!(["203.0.113.0/24"])).await;
        assert_eq!(rig.author_reads(ELSEWHERE).await, 403);
        let cleared = rig.save(ROLE, json!([])).await;
        assert_eq!(cleared.body["data"]["ip_allow"], json!([]));
        assert_eq!(rig.author_reads(ELSEWHERE).await, 200);
        assert_eq!(rig.author_reads(HERE).await, 200);
    })
    .await;
}

#[tokio::test]
async fn without_the_roles_privilege_it_is_403() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let editor = common::sign_in(&rig.app, "editor@example.com", EDITOR_PW).await;
        // The list is not judged first: a bad one gets the same answer.
        for list in [json!(["203.0.113.0/24"]), json!(["the office"])] {
            let body = json!({"name": "Shift", "ip_allow": list});
            for route in [("PATCH", ROLE), ("POST", "/roles")] {
                let a = rig.call(HERE, route, &editor, body.clone()).await;
                assert_eq!(a.status, 403, "{route:?}: {}", a.body);
            }
        }
        assert_eq!(
            rig.admin("GET", ROLE, Value::Null).await["ip_allow"],
            json!([])
        );
    })
    .await;
}

#[tokio::test]
async fn the_change_is_in_the_activity_log() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        rig.save(ROLE, json!(["203.0.113.7"])).await;
        rig.save(ROLE, json!([])).await;
        rig.admin("PATCH", ROLE, json!({"description": "x"})).await;
        let new = json!({"name": "Shift", "ip_allow": ["203.0.113.7"]});
        rig.admin("POST", "/roles", new).await;
        rig.admin("POST", "/roles", json!({"name": "Plain"})).await;
        let log = rig
            .admin("GET", "/activity?collection=roles&limit=5", Value::Null)
            .await;
        let seen: Vec<_> = log.as_array().unwrap().iter().collect();
        let lists = |e: &Value| (e["before"].clone(), e["after"].clone());
        let (none, one) = (
            json!({"ip_allow": []}),
            json!({"ip_allow": ["203.0.113.7/32"]}),
        );
        let newest_first = [
            (Value::Null, Value::Null),
            (Value::Null, one.clone()),
            (Value::Null, Value::Null),
            (one.clone(), none.clone()),
            (none, one),
        ];
        let shown: Vec<_> = seen.iter().map(|e| lists(e)).collect();
        assert_eq!(shown, newest_first, "{log}");
    })
    .await;
}
