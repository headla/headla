//! `based_on` of `POST /roles` and `PATCH /roles/{id}` (issue #1198): the one role a role is based on is saved, shown, checked and
//! cleared, and it counts from the next request on.
//!
//! The closest test is `turning_it_off_on_an_administrator_role_is_refused` in `panel.rs`, which sets another field of a role. It
//! cannot be extended: a base is about two roles and what the members of one gain, and that file is near the 300-line limit.

mod common;
#[path = "based_on/rights_and_log.rs"]
mod rights_and_log;

use headla_core::{ANON_ROLE, AUTHENTICATED_ROLE};
use headla_testkit::{with_env, Env};
use serde_json::{json, Value};

/// The router of a project with the demo content, and the token of its administrator.
struct Rig {
    app: axum::Router,
    admin: String,
}

async fn rig(env: &Env) -> Rig {
    let (app, admin) = common::as_admin(env).await;
    Rig { app, admin }
}

impl Rig {
    /// (status, body) of one call as the administrator.
    async fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        self.call_as(&self.admin, method, path, body).await
    }

    async fn call_as(&self, who: &str, method: &str, path: &str, body: Value) -> (u16, Value) {
        common::send(&self.app, method, path, Some(who), &body.to_string()).await
    }

    /// The data of a call as the administrator that has to succeed.
    async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let (st, v) = self.call(method, path, body).await;
        assert!(st < 300, "{method} {path}: {st} {v}");
        v["data"].clone()
    }

    /// The id of a new role with the key `key`, based on `base` when one is given.
    async fn role(&self, key: &str, base: Option<&str>) -> String {
        let mut body = json!({ "name": key });
        if let Some(base) = base {
            body["based_on"] = json!(base);
        }
        let made = self.ok("POST", "/roles", body).await;
        let id = made["id"].as_str().expect("an id").to_string();
        self.ok("PATCH", &format!("/roles/{id}"), json!({ "key": key }))
            .await;
        id
    }

    /// The base `GET /roles/{role}` shows; None when the answer has no such member.
    async fn base(&self, role: &str) -> Option<Value> {
        let read = self.ok("GET", &format!("/roles/{role}"), Value::Null).await;
        read.get("based_on").cloned()
    }

    /// `PATCH /roles/{role}` with the base `base` is refused at the field, for the reason `says`, and changes nothing.
    async fn refused(&self, role: &str, base: Value, says: &str) {
        let before = self.base(role).await;
        let path = format!("/roles/{role}");
        let (st, v) = self.call("PATCH", &path, json!({ "based_on": base })).await;
        assert_eq!(
            (st, &v["errors"][0]["field"]),
            (400, &json!("based_on")),
            "{v}"
        );
        let said = v["errors"][0]["message"].as_str().unwrap_or_default();
        assert!(said.contains(says), "{said:?} does not say {says:?}");
        assert_eq!(self.base(role).await, before, "nothing is saved");
    }
}

#[tokio::test]
async fn based_on_is_saved_and_shown() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let author = rig.ok("GET", "/roles/author", Value::Null).await["id"].clone();
        let body = json!({"name": "Lead", "based_on": author});
        let made = rig.ok("POST", "/roles", body).await;
        assert_eq!(made["based_on"], author);
        let lead = made["id"].as_str().expect("an id");
        // A change that does not name the base leaves it.
        let named = json!({"name": "Leader"});
        let named = rig.ok("PATCH", &format!("/roles/{lead}"), named).await;
        assert_eq!(named["based_on"], author);
        let list = rig.ok("GET", "/roles", Value::Null).await;
        let list = list.as_array().cloned().unwrap_or_default();
        let based: Vec<_> = list.iter().filter_map(|r| r.get("based_on")).collect();
        assert_eq!(based, [&author], "left out of a role without a base");
        // `null` clears it; a new role may be made with `null` too.
        let cleared = rig
            .ok(
                "PATCH",
                &format!("/roles/{lead}"),
                json!({"based_on": null}),
            )
            .await;
        assert_eq!(cleared.get("based_on"), None, "{cleared}");
        assert_eq!(rig.base(lead).await, None);
        let body = json!({"name": "Plain", "based_on": null});
        let plain = rig.ok("POST", "/roles", body).await;
        assert_eq!(plain.get("based_on"), None, "{plain}");
    })
    .await;
}

#[tokio::test]
async fn based_on_takes_an_id_or_a_key() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let author = rig.ok("GET", "/roles/author", Value::Null).await["id"].clone();
        let id = author.as_str().expect("an id");
        for (name, reference) in [("by-id", id), ("by-key", "author")] {
            let made = rig.role(name, Some(reference)).await;
            assert_eq!(rig.base(&made).await.as_ref(), Some(&author), "made {name}");
            let later = rig.role(&format!("{name}-later"), None).await;
            let path = format!("/roles/{later}");
            let set = rig.ok("PATCH", &path, json!({ "based_on": reference }));
            assert_eq!(set.await["based_on"], author, "changed {name}");
        }
    })
    .await;
}

#[tokio::test]
async fn based_on_itself_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let id = rig.role("lead", None).await;
        for itself in [id.as_str(), "lead"] {
            rig.refused(&id, json!(itself), "itself").await;
        }
    })
    .await;
}

#[tokio::test]
async fn a_loop_of_two_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        rig.role("a", None).await;
        rig.role("b", Some("a")).await;
        rig.refused("a", json!("b"), "loop").await;
    })
    .await;
}

#[tokio::test]
async fn a_loop_of_three_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        // A longer chain without a loop is fine.
        for (role, base) in [
            ("a", None),
            ("b", Some("a")),
            ("c", Some("b")),
            ("d", Some("c")),
        ] {
            rig.role(role, base).await;
        }
        rig.refused("a", json!("c"), "loop").await;
    })
    .await;
}

#[tokio::test]
async fn a_base_that_is_public_signed_in_or_administrator_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        rig.role("lead", None).await;
        for base in [ANON_ROLE, "anon", AUTHENTICATED_ROLE, "administrator"] {
            rig.refused("lead", json!(base), "can't be based on").await;
            let body = json!({"name": "New", "based_on": base});
            let (st, v) = rig.call("POST", "/roles", body).await;
            assert_eq!(
                (st, &v["errors"][0]["field"]),
                (400, &json!("based_on")),
                "{v}"
            );
        }
        let (st, _) = rig.call("GET", "/roles/new", Value::Null).await;
        assert_eq!(st, 404, "a refused role is not made");
    })
    .await;
}

#[tokio::test]
async fn a_base_on_public_signed_in_or_administrator_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        for role in ["anon", "authenticated", "administrator"] {
            rig.refused(role, json!("author"), "can't have a base")
                .await;
        }
    })
    .await;
}

#[tokio::test]
async fn an_unknown_base_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        rig.role("lead", Some("author")).await;
        let policy = json!({"name": "Reviewing"});
        let policy = rig.ok("POST", "/access-policies", policy).await["id"].clone();
        // An access policy is no role.
        for unknown in [json!("ghost"), json!(""), policy] {
            rig.refused("lead", unknown, "doesn't exist").await;
        }
        for no_text in [json!(7), json!(false), json!(["author"])] {
            rig.refused("lead", no_text, "id or key").await;
        }
    })
    .await;
}

#[tokio::test]
async fn clearing_the_base_takes_the_grants_away_on_the_next_request() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let lead = rig.role("lead", Some("author")).await;
        let (email, password) = ("lead@example.com", "a lead of authors 5521");
        let person = json!({"email": email, "password": password, "roles": [lead]});
        rig.ok("POST", "/users", person).await;
        let member = common::sign_in(&rig.app, email, password).await;
        // The author reads the files, the public does not.
        let read = || rig.call_as(&member, "GET", "/files", Value::Null);
        assert_eq!(read().await.0, 200);
        let path = format!("/roles/{lead}");
        for (base, status) in [(json!(null), 403), (json!("author"), 200)] {
            rig.ok("PATCH", &path, json!({ "based_on": base })).await;
            assert_eq!(read().await.0, status, "with the base {base}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_role_others_are_based_on_cannot_be_deleted() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        rig.role("crew", None).await;
        rig.role("lead", Some("crew")).await;
        rig.role("deputy", Some("crew")).await;
        rig.role("aide", Some("lead")).await;
        let (st, v) = rig.call("DELETE", "/roles/crew", Value::Null).await;
        assert_eq!(st, 409, "{v}");
        let said = v["detail"].as_str().unwrap_or_default();
        assert!(said.contains("\"deputy\", \"lead\""), "{said}");
        assert!(!said.contains("aide"), "not based on it directly: {said}");
        for role in ["aide", "lead", "deputy", "crew"] {
            rig.ok("DELETE", &format!("/roles/{role}"), Value::Null)
                .await;
        }
    })
    .await;
}
