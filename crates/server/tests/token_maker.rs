//! The person behind an API token, through the real router and PostgreSQL (issue #803): an item a token writes records the
//! person who made the token in its "made by" and "changed by" fields, and the token stops working once that person loses the
//! token's role or is deleted. It also stops while that person holds another role with a block that the token's role does not have
//! (issue #1854).
//!
//! New file: the closest tests, `uploads_by_a_token_record_its_person` (files_refused.rs) and the token tests in api_tokens.rs,
//! cover a file, not an item, and both files are already near the 300-line limit.

mod common;

use common::api::{as_admin, error_fields, ok};
use common::{send, Services};
use headla_testkit::with_env;
use serde_json::{json, Value};

const NOTES: &str = "notes_803";
const EMAIL: &str = "notes-803@example.com";
const PW: &str = "a person who takes notes 8031";

/// A collection with a title, a "made by" and a "changed by" field, and a new role that may read, add and change its items and
/// make tokens, with one person in it. Returns (role id, person id, the person's access token).
async fn note_takers(s: &Services, admin: &str) -> (Value, Value, String) {
    let body = json!({"collection": NOTES, "meta": {"id_type": "number"}, "fields": [{"field": "title", "type": "string"}]});
    ok(s, "POST", "/collections", admin, body).await;
    for (field, kind) in [("made_by", "user-created"), ("changed_by", "user-updated")] {
        let body = json!({"field": field, "type": "string", "meta": {"kind": [kind]}});
        ok(s, "POST", &format!("/fields/{NOTES}"), admin, body).await;
    }
    let role = ok(s, "POST", "/roles", admin, json!({"name": "Note takers"})).await["id"].clone();
    let rights = [(NOTES, "select"), (NOTES, "insert"), (NOTES, "update")];
    for (collection, privilege) in rights.into_iter().chain([("headla:tokens", "insert")]) {
        let grant = json!({"role": role, "collection": collection, "privilege": privilege, "effect": "allow"});
        ok(s, "POST", "/permissions", admin, grant).await;
    }
    let new = json!({"email": EMAIL, "password": PW, "roles": [role]});
    let person = ok(s, "POST", "/users", admin, new).await["id"].clone();
    (role, person, common::access_token(s, EMAIL, PW).await)
}

/// The status and `code` of a read of the notes with `token`.
async fn read_with(s: &Services, token: &str) -> (u16, Value) {
    let a = send(
        s,
        "GET",
        &format!("/items/{NOTES}"),
        Some(token),
        Value::Null,
    )
    .await;
    (a.status, a.body["code"].clone())
}

#[tokio::test]
async fn an_item_written_by_a_token_records_its_maker_who_must_keep_the_role() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let (role, person, own) = note_takers(&s, &admin).await;
        let key = json!({"name": "Script", "role": role});
        let made = ok(&s, "POST", "/tokens", &own, key).await;
        let secret = made["secret"].as_str().unwrap_or_default().to_string();
        let path = format!("/items/{NOTES}");
        let note = ok(
            &s,
            "POST",
            &path,
            &secret,
            json!({"title": "From a script"}),
        )
        .await;
        assert_eq!((&note["made_by"], &note["changed_by"]), (&person, &person));
        let one = format!("{path}/{}", note["id"]);
        let changed = ok(&s, "PATCH", &one, &secret, json!({"title": "Again"})).await;
        assert_eq!(changed["changed_by"], person);
        let user = format!("/users/{}", person.as_str().unwrap_or_default());
        ok(&s, "PATCH", &user, &admin, json!({"roles": []})).await;
        let refused = (401, json!("INVALID_TOKEN"));
        assert_eq!(read_with(&s, &secret).await, refused, "role taken away");
        ok(&s, "PATCH", &user, &admin, json!({"roles": [role]})).await;
        assert_eq!(read_with(&s, &secret).await.0, 200, "role given back");
        let gone = send(&s, "DELETE", &user, Some(&admin), Value::Null).await;
        assert_eq!(gone.status, 204, "{}", gone.body);
        assert_eq!(read_with(&s, &secret).await, refused, "maker deleted");
    })
    .await;
}

/// A new role whose only grant blocks reading the notes: its id.
async fn no_notes(s: &Services, admin: &str) -> Value {
    let new = json!({"name": "No notes"});
    let role = ok(s, "POST", "/roles", admin, new).await["id"].clone();
    let block = json!({"role": role, "collection": NOTES, "privilege": "select", "effect": "deny"});
    ok(s, "POST", "/permissions", admin, block).await;
    role
}

/// Issue #1854: with a role that blocks the notes the maker is refused, so the token is too, and no other one can be made.
///
/// The closest test, the one above, was this one's place until it passed the 50 lines of a function (issue #1888).
#[tokio::test]
async fn a_token_stops_while_its_maker_holds_a_role_that_blocks_what_it_reads() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let (role, person, own) = note_takers(&s, &admin).await;
        let key = |name: &str| json!({"name": name, "role": role});
        let made = ok(&s, "POST", "/tokens", &own, key("Script")).await;
        let secret = made["secret"].as_str().unwrap_or_default().to_string();
        assert_eq!(read_with(&s, &secret).await.0, 200, "before the block");
        let user = format!("/users/{}", person.as_str().unwrap_or_default());
        let both = json!({"roles": [role, no_notes(&s, &admin).await]});
        ok(&s, "PATCH", &user, &admin, both).await;
        let own = common::access_token(&s, EMAIL, PW).await;
        assert_eq!(read_with(&s, &own).await.0, 403, "the maker");
        let refused = (401, json!("INVALID_TOKEN"));
        assert_eq!(read_with(&s, &secret).await, refused, "a block given");
        let a = send(&s, "POST", "/tokens", Some(&own), key("Another")).await;
        let named = (a.status, error_fields(&a.body));
        assert_eq!(named, (400, vec!["role".into()]));
        ok(&s, "PATCH", &user, &admin, json!({"roles": [role]})).await;
        assert_eq!(read_with(&s, &secret).await.0, 200, "the block taken away");
    })
    .await;
}
