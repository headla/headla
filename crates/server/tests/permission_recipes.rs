//! The guide to permissions (`docs/permissions.md`, issue #1382) says what the server does: every request the page writes is sent to a
//! server as it stands there, and each recipe then has a request that is allowed and one that is refused.
//!
//! New file. The closest tests are `every_request_of_the_page_on_queries_is_answered` (`crates/api/tests/reference_examples.rs`), which
//! only reads and asks as an administrator, and, one for each recipe, those named at the tests below. None can be extended: they set
//! their grants up themselves, and a recipe is right only when the requests of the page alone set it up.

mod common;
#[path = "permission_recipes/page.rs"]
mod page;
#[path = "permission_recipes/sending.rs"]
mod sending;

use common::api::{as_admin, ok};
use common::{access_token, send, send_via, Services, Via};
use headla_testkit::with_env;
use page::{halves, parts, requests};
use sending::{follow, refused, set_up};
use serde_json::{json, Value};

const PW: &str = "a person of a recipe 1382";

/// Makes the person `name@example.com` with the role `role`; returns their id.
async fn member(s: &Services, admin: &str, name: &str, role: &str) -> Value {
    let new = json!({"email": format!("{name}@example.com"), "password": PW, "roles": [role]});
    ok(s, "POST", "/users", admin, new).await["id"].clone()
}

/// A new person with the role `role`: their id and an access token.
async fn person(s: &Services, admin: &str, name: &str, role: &str) -> (Value, String) {
    let id = member(s, admin, name, role).await;
    (
        id,
        access_token(s, &format!("{name}@example.com"), PW).await,
    )
}

#[tokio::test]
async fn the_server_takes_every_request_of_the_guide() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let guide = halves().0;
        assert!(requests(&guide).len() >= 9, "{:?}", requests(&guide));
        follow(&s, &admin, None, &guide).await;
    })
    .await;
}

// Closest test: the one above, which sends the same requests as the administrator, who is refused nothing.
#[tokio::test]
async fn a_manager_of_roles_sends_every_request_but_two() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let made = ok(&s, "POST", "/roles", &admin, json!({"name": "Managers"})).await;
        for action in ["select", "insert", "update", "delete"] {
            let grant = json!({"role": made["id"], "collection": "headla:roles", "privilege": action, "effect": "allow"});
            ok(&s, "POST", "/permissions", &admin, grant).await;
        }
        let (_, manager) = person(&s, &admin, "manager", made["id"].as_str().unwrap()).await;
        follow(&s, &admin, Some(&manager), &halves().0).await;
        for (_, text) in parts() {
            follow(&s, &admin, Some(&manager), &text).await;
        }
    })
    .await;
}

/// The post at `uri` of `ada` is refused to `ben`, who has the same role; so is a post in Ada's name, and Ada herself may not delete.
async fn only_the_author_changes(
    s: &Services,
    uri: &str,
    (ada, ada_token): (&Value, &str),
    ben_token: &str,
) {
    let taken = json!({"title": "Taken over"});
    let as_ada = json!({"title": "Not by Ada", "author": ada});
    for (method, uri, token, body, what) in [
        ("PATCH", uri, ben_token, taken, "another person's post"),
        ("POST", "/items/posts", ben_token, as_ada, "another's name"),
        ("DELETE", uri, ada_token, Value::Null, "no grant to delete"),
    ] {
        refused(&send(s, method, uri, Some(token), body).await, what);
    }
}

// Closest test: `a_batch_create_fills_each_item` (`grant_presets.rs`) and the author of the demo, whose rule goes through a link.
#[tokio::test]
async fn authors_edit_only_their_own_posts() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let role = set_up(&s, &admin, "authors_edit_only_their_own_posts").await;
        let (ada, ada_token) = person(&s, &admin, "ada", &role).await;
        let (_, ben_token) = person(&s, &admin, "ben", &role).await;
        let post = ok(
            &s,
            "POST",
            "/items/posts",
            &ada_token,
            json!({"title": "Mine"}),
        )
        .await;
        assert_eq!(
            (&post["author"], &post["status"]),
            (&ada, &json!("draft")),
            "filled in by the server"
        );
        let uri = format!("/items/posts/{}", post["id"].as_str().unwrap());
        let edited = ok(
            &s,
            "PATCH",
            &uri,
            &ada_token,
            json!({"title": "Still mine"}),
        )
        .await;
        assert_eq!(edited["title"], "Still mine");
        // Everybody with the role reads the post, and only its author changes it.
        assert_eq!(
            ok(&s, "GET", &uri, &ben_token, Value::Null).await["title"],
            "Still mine"
        );
        only_the_author_changes(&s, &uri, (&ada, &ada_token), &ben_token).await;
        assert_eq!(
            ok(&s, "GET", &uri, &admin, Value::Null).await["title"],
            "Still mine"
        );
    })
    .await;
}

// Closest test: `a_person_without_grants_reads_what_the_public_reads` (`public_role.rs`), about the public grants of the demo.
#[tokio::test]
async fn the_public_reads_only_published_items() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        set_up(&s, &admin, "the_public_reads_only_published_items").await;
        let mut uris = vec![];
        for status in ["draft", "published"] {
            let new = json!({"title": status, "status": status});
            let made = ok(&s, "POST", "/items/posts", &admin, new).await;
            uris.push(format!("/items/posts/{}", made["id"].as_str().unwrap()));
        }
        let list = send(&s, "GET", "/items/posts?fields=title", None, Value::Null).await;
        assert_eq!(
            (list.status, &list.body["data"]),
            (200, &json!([{"title": "published"}]))
        );
        assert_eq!(
            send(&s, "GET", &uris[1], None, Value::Null).await.status,
            200
        );
        // A draft is answered like an id that no post has.
        for uri in [
            &uris[0],
            "/items/posts/0190c5a0-0000-7000-8000-000000000000",
        ] {
            let hidden = send(&s, "GET", uri, None, Value::Null).await;
            let said = (hidden.status, &hidden.body["code"], &hidden.body["detail"]);
            assert_eq!(
                said,
                (404, &json!("RESOURCE_NOT_FOUND"), &json!("Item not found.")),
                "{uri}"
            );
        }
        let new = json!({"title": "From a visitor"});
        refused(
            &send(&s, "POST", "/items/posts", None, new).await,
            "a visitor writes",
        );
    })
    .await;
}

// Closest test: `a_help_desk_changes_the_fields_of_people_its_grant_names` (`grant_columns.rs`), which may also change the status.
#[tokio::test]
async fn the_help_desk_changes_names_and_not_roles() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let role = set_up(&s, &admin, "the_help_desk_changes_names_and_not_roles").await;
        let (_, desk) = person(&s, &admin, "desk", &role).await;
        let other = ok(&s, "POST", "/roles", &admin, json!({"name": "Helped"})).await;
        let (helped, _) = person(&s, &admin, "helped", other["id"].as_str().unwrap()).await;
        let uri = format!("/users/{}", helped.as_str().unwrap());
        let names = json!({"first_name": "Hal", "last_name": "Moss"});
        let changed = ok(&s, "PATCH", &uri, &desk, names).await;
        assert_eq!(
            (&changed["first_name"], &changed["last_name"]),
            (&json!("Hal"), &json!("Moss"))
        );
        // The new name alone would be saved, so a server that saves part of a refused request is found out.
        for change in [
            json!({"first_name": "Half", "roles": [role]}),
            json!({"first_name": "Half", "password": "another long password 1382"}),
        ] {
            refused(
                &send(&s, "PATCH", &uri, Some(&desk), change.clone()).await,
                &change.to_string(),
            );
        }
        assert_eq!(
            ok(&s, "GET", &uri, &admin, Value::Null).await,
            changed,
            "nothing else changed"
        );
    })
    .await;
}

// Closest test: `a_request_from_outside_is_403_and_a_security_event_is_recorded` (`role_addresses.rs`), which plants the list with SQL.
#[tokio::test]
async fn a_role_works_from_the_office_only() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let role = set_up(&s, &admin, "a_role_works_from_the_office_only").await;
        member(&s, &admin, "clerk", &role).await;
        let call = |peer, method, uri, token: Option<String>, body: Value| {
            let s = s.clone();
            let via = Via {
                edge: None,
                peer: Some(peer),
            };
            async move { send_via(&s, &via, (method, uri), (token.as_deref(), body), &[]).await }
        };
        let (office, home) = ("203.0.113.7:4000", "198.51.100.7:4000");
        let who = json!({"email": "clerk@example.com", "password": PW});
        refused(
            &call(home, "POST", "/auth/login", None, who.clone()).await,
            "a sign-in from home",
        );
        let signed = call(office, "POST", "/auth/login", None, who).await;
        let clerk = signed.body["data"]["access_token"]
            .as_str()
            .map(String::from);
        assert!(clerk.is_some(), "{}", signed.body);
        let inside = call(office, "GET", "/items/posts", clerk.clone(), Value::Null).await;
        assert_eq!(inside.status, 200, "{}", inside.body);
        refused(
            &call(home, "GET", "/items/posts", clerk, Value::Null).await,
            "from home",
        );
    })
    .await;
}
