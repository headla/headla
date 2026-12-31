//! Issue #1142 through the API router of this crate: a grant to read people that is limited to some fields. The rules themselves are
//! tested with fake repositories in `crates/services/src/users/seen_tests.rs`; these hold the JSON of every route that shows a person.
//!
//! Closest existing test: `a_column_list_stored_earlier_is_read_as_before` in `crates/server/tests/grant_columns.rs`, which reads one list.
//! It cannot be extended for this: the merge gate runs only the tests of the crate a change is in, so the shape `headla-api` writes needs a
//! test in `headla-api` (as `abilities.rs` says too).

mod common;

use common::{call, sign_in};
use headla_testkit::http::request;
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::{json, Value};

const EMAIL: &str = "limited-1142@example.com";
const PASSWORD: &str = "a person who reads some fields 1142";

/// The API, the administrator's token, and the id, the role and the token of a person who holds the grants on people given to `with`.
struct Kit {
    app: axum::Router,
    admin: String,
    id: String,
    role: Value,
    token: String,
}

impl Kit {
    async fn new(env: &Env) -> Kit {
        let app = common::app(env);
        let admin = sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let mut kit = Kit {
            app,
            admin,
            id: String::new(),
            role: Value::Null,
            token: String::new(),
        };
        kit.role = kit.done("POST", "/roles", json!({"name": "Limited"})).await["id"].clone();
        let person =
            json!({"email": EMAIL, "password": PASSWORD, "first_name": "Lim", "roles": [kit.role]});
        let made = kit.done("POST", "/users", person).await;
        kit.id = made["id"].as_str().unwrap().to_string();
        kit.token = sign_in(&kit.app, EMAIL, PASSWORD).await;
        kit
    }

    /// A call of the administrator that must succeed; its data.
    async fn done(&self, method: &str, uri: &str, body: Value) -> Value {
        let ask = request(method, uri, Some(&self.admin), &body.to_string());
        let (st, v) = call(&self.app, ask).await;
        assert!(st < 300, "{method} {uri}: {st} {v}");
        v["data"].clone()
    }

    /// Give the person's role `privilege` on people, limited to `columns` (null: the whole grant).
    async fn grant(&self, privilege: &str, columns: Value) {
        let grant = json!({"role": self.role, "collection": "headla:users", "privilege": privilege, "effect": "allow", "columns": columns});
        self.done("POST", "/permissions", grant).await;
    }

    /// A call of the limited person: the status and the body.
    async fn ask(&self, method: &str, uri: &str, body: Value) -> (u16, Value) {
        let text = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        call(&self.app, request(method, uri, Some(&self.token), &text)).await
    }
}

/// The names of the fields of a person as they were sent, in order of the alphabet.
fn names(person: &Value) -> Vec<String> {
    let mut names: Vec<String> = person.as_object().unwrap().keys().cloned().collect();
    names.sort();
    names
}

/// Someone else than the limited person, as the administrator reads them: the demo editor.
async fn editor(kit: &Kit) -> Value {
    let all = kit.done("GET", "/users", Value::Null).await;
    let mut people = all.as_array().unwrap().iter();
    people
        .find(|p| p["email"] == "editor@example.com")
        .cloned()
        .unwrap()
}

#[tokio::test]
async fn hidden_fields_are_left_out_of_every_answer_that_shows_a_person() {
    with_env(true, |env| async move {
        let kit = Kit::new(&env).await;
        let whole = editor(&kit).await;
        let one = format!("/users/{}", whole["id"].as_str().unwrap());
        for privilege in ["update", "insert"] {
            kit.grant(privilege, Value::Null).await;
        }
        kit.grant("select", json!(["first_name", "last_access"]))
            .await;
        let shown = ["first_name", "id", "last_access"];
        let (st, list) = kit.ask("GET", "/users", Value::Null).await;
        assert_eq!(st, 200, "{list}");
        for person in list["data"].as_array().unwrap() {
            assert_eq!(names(person), shown, "{person}");
        }
        let (_, read) = kit.ask("GET", &one, Value::Null).await;
        assert_eq!(names(&read["data"]), shown, "{read}");
        assert_eq!(read["data"]["first_name"], whole["first_name"]);
        // The answer of a change is no way around the list, whatever the change is.
        let (st, saved) = kit.ask("PATCH", &one, json!({"last_name": "Edited"})).await;
        assert_eq!(
            (st, names(&saved["data"])),
            (200, shown.map(String::from).to_vec()),
            "{saved}"
        );
        let new = json!({"email": "made-1142@example.com", "password": PASSWORD});
        let (st, made) = kit.ask("POST", "/users", new).await;
        assert_eq!(
            (st, names(&made["data"])),
            (200, shown.map(String::from).to_vec()),
            "{made}"
        );
        // Their own record is theirs, also in the answer of a change they make to it.
        let (_, me) = kit.ask("GET", "/users/me", Value::Null).await;
        assert_eq!(
            (&me["data"]["email"], &me["data"]["status"]),
            (&json!(EMAIL), &json!("active"))
        );
        let (_, own) = kit
            .ask("PATCH", "/users/me", json!({"last_name": "Own"}))
            .await;
        assert_eq!(
            (&own["data"]["email"], &own["data"]["last_name"]),
            (&json!(EMAIL), &json!("Own"))
        );
        // A name of theirs is not stored at any length (issue #1883).
        let long = json!({"first_name": "x".repeat(101)});
        let (st, no) = kit.ask("PATCH", "/users/me", long).await;
        assert_eq!(
            (st, &no["code"], &no["errors"][0]["field"]),
            (400, &json!("VALIDATION_FAILED"), &json!("first_name")),
            "{no}"
        );
        // The whole grant shows what the administrator sees.
        kit.grant("select", Value::Null).await;
        let (_, read) = kit.ask("GET", &one, Value::Null).await;
        assert_eq!(names(&read["data"]), names(&whole), "{read}");
    })
    .await;
}

#[tokio::test]
async fn a_hidden_field_cannot_be_asked_about() {
    with_env(true, |env| async move {
        let kit = Kit::new(&env).await;
        kit.grant("select", json!(["first_name"])).await;
        for query in [
            "sort=email",
            "sort=first_name,-email",
            "filter[email][_eq]=editor@example.com",
            // {"_or":[{"email":{"_starts_with":"editor"}}]}
            "filter=%7B%22_or%22:%5B%7B%22email%22:%7B%22_starts_with%22:%22editor%22%7D%7D%5D%7D",
        ] {
            let (st, v) = kit.ask("GET", &format!("/users?{query}"), Value::Null).await;
            assert_eq!((st, v["code"].as_str()), (403, Some("PERMISSION_DENIED")), "{query}: {v}");
            assert!(v.to_string().contains("email"), "the refusal names the field: {v}");
        }
        let (st, _) = kit.ask("GET", "/users?sort=-first_name", Value::Null).await;
        assert_eq!(st, 200, "a field they may read");
        let (st, v) = kit.ask("GET", "/users?sort=nope", Value::Null).await;
        assert_eq!((st, v["code"].as_str()), (400, Some("INVALID_QUERY_PARAMETER")), "no field at all: {v}");
        // A search for a hidden address finds no more than a search for nothing, and the address is never in the answer.
        let (_, found) = kit.ask("GET", "/users?search=editor@example.com", Value::Null).await;
        let (_, all) = kit.ask("GET", "/users", Value::Null).await;
        assert_eq!(found["data"], all["data"]);
        assert!(!found.to_string().contains("example.com"), "{found}");
        // Nor does the order of the answer tell the order of the addresses (issue #1356).
        let ids: Vec<&str> = all["data"].as_array().unwrap().iter().filter_map(|p| p["id"].as_str()).collect();
        assert!(ids.len() > 3 && ids.is_sorted(), "by the id: {ids:?}");
        // Where a person is signed in is no field of theirs, so a limited grant does not reach it.
        let other = editor(&kit).await["id"].as_str().unwrap().to_string();
        let (st, _) = kit.ask("GET", &format!("/users/{other}/sessions"), Value::Null).await;
        assert_eq!(st, 403);
        let (_, may) = kit.ask("GET", "/users/me/abilities", Value::Null).await;
        let people = json!({"on": "headla:users", "privileges": ["select"], "read_fields": ["first_name", "id"]});
        assert!(may["data"]["granted"].as_array().unwrap().contains(&people), "{may}");
    })
    .await;
}

/// What `GET /users/me/abilities` says of the grant on `on` for the limited person: the entry, or null when it is left out.
async fn entry(kit: &Kit, on: &str) -> Value {
    let (_, may) = kit.ask("GET", "/users/me/abilities", Value::Null).await;
    let all = may["data"]["granted"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    all.into_iter()
        .find(|g| g["on"] == on)
        .unwrap_or(Value::Null)
}

// Closest test: `a_hidden_field_cannot_be_asked_about` above, which reads the list of a limited read from the same answer; it is about
// what a person may ask for, and this one about what they may write (issue #1249), so it cannot be extended.
#[tokio::test]
async fn the_abilities_name_the_fields_of_a_limited_grant() {
    with_env(true, |env| async move {
        let kit = Kit::new(&env).await;
        kit.grant("select", Value::Null).await;
        kit.grant("update", json!(["status", "first_name"])).await;
        kit.grant("insert", json!(["password", "email"])).await;
        // A list on a project setting is told as well, and one on a right to read is no list of what may be written.
        let setting = json!({"role": kit.role, "collection": "headla:settings", "privilege": "update", "effect": "allow", "columns": ["project_name"]});
        kit.done("POST", "/permissions", setting).await;
        let people = entry(&kit, "headla:users").await;
        assert_eq!(people["update_fields"], json!(["first_name", "id", "status"]), "{people}");
        assert_eq!(people["insert_fields"], json!(["email", "id", "password"]), "{people}");
        assert!(people.get("read_fields").is_none(), "the read is whole: {people}");
        assert_eq!(entry(&kit, "headla:settings").await["update_fields"], json!(["id", "project_name"]));
        // A whole grant says nothing: every field may be written.
        kit.grant("update", Value::Null).await;
        let people = entry(&kit, "headla:users").await;
        assert!(people.get("update_fields").is_none(), "a whole grant beside the list reaches all: {people}");
        assert_eq!(people["insert_fields"], json!(["email", "id", "password"]), "{people}");
        // The administrator may write everything, and says nothing of lists.
        let (_, root) = call(&kit.app, request("GET", "/users/me/abilities", Some(&kit.admin), "")).await;
        let granted = root["data"]["granted"].to_string();
        assert!(!granted.contains("update_fields") && !granted.contains("insert_fields"), "{granted}");
    })
    .await;
}
