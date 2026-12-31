//! A saved value of a field that was deleted since is a value that is not valid: nobody was refused a right, so its security event is
//! `input_validation_fail`, and that of a field hidden from the caller stays `authz_fail` (issue #1524). Only the log tells the two apart.
//!
//! The closest tests are `the_log_names_the_real_reason` and `publishing_a_draft_does_not_name_a_hidden_column_in_it` in
//! `hidden_columns.rs`. They cannot be extended: that file is at the size limit, and the model has to change between the two answers.

mod common;

use common::api::{as_admin, ok};
use common::capture::capture;
use common::{access_token, send, Services};
use headla_testkit::with_env;
use serde_json::{json, Value};

const MAY_NOT: &str = "You don't have permission to use field \"email\" in \"authors\".";
const DELETED: &str = "Field \"codename\" doesn't exist in collection \"authors\".";

/// The token of a person who may change the `name` of an author, and who reads what the public reads: every column but `email` and those
/// that are added.
async fn namer(s: &Services, admin: &str) -> String {
    let role = ok(s, "POST", "/roles", admin, json!({"name": "Namers"})).await["id"].clone();
    let grant =
        json!({"role": role, "collection": "authors", "privilege": "update", "columns": ["name"]});
    ok(s, "POST", "/permissions", admin, grant).await;
    let (email, pw) = ("namer-1524@example.com", "a person who names authors 1524");
    let new = json!({"email": email, "password": pw, "roles": [role]});
    ok(s, "POST", "/users", admin, new).await;
    access_token(s, email, pw).await
}

/// A new author whose first version holds `data`, and whose draft holds it too: the address of the author.
async fn saved(s: &Services, admin: &str, data: &Value) -> String {
    let mut first = data.clone();
    first["name"] = json!("Then");
    let made = ok(s, "POST", "/items/authors", admin, first).await;
    let author = format!("/items/authors/{}", made["id"]);
    ok(s, "PATCH", &format!("{author}/draft"), admin, data.clone()).await;
    author
}

/// What `who` is told when they POST `body` to `uri` (status, code and words), and the security events of it.
async fn posted(
    s: &Services,
    who: &str,
    (uri, body): (&str, Value),
) -> ((u16, Value, Value), Vec<String>) {
    let (sink, _guard) = capture().await;
    let told = send(s, "POST", uri, Some(who), body).await;
    let said = (told.body["code"].clone(), told.body["detail"].clone());
    ((told.status, said.0, said.1), sink.events())
}

/// What `who` is told when they publish the draft of `author` as it is, and the security events of it.
async fn published(
    s: &Services,
    (admin, who): (&str, &str),
    author: &str,
) -> ((u16, Value, Value), Vec<String>) {
    let draft = ok(s, "GET", &format!("{author}/draft"), admin, Value::Null).await;
    let seen = json!({"version": draft["version"]});
    posted(s, who, (&format!("{author}/publish"), seen)).await
}

fn is_one_event(events: &[String], kind: &str, reason: &str) {
    assert_eq!(events.len(), 1, "{events:?}");
    for want in [
        format!("event={kind} "),
        format!("reason=\"{reason}\""),
        "fields=[]".into(),
    ] {
        assert!(events[0].contains(&want), "{want} missing in {}", events[0]);
    }
}

#[tokio::test]
async fn a_saved_field_that_was_deleted_is_a_refused_value_and_a_hidden_one_a_failed_authorization()
{
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let namer = namer(&s, &admin).await;
        let codename = json!({"field": "codename", "type": "string"});
        ok(&s, "POST", "/fields/authors", &admin, codename).await;
        let hidden = saved(&s, &admin, &json!({"email": "hidden-1524@example.com"})).await;
        let deleted = saved(&s, &admin, &json!({"codename": "Falcon"})).await;
        ok(
            &s,
            "DELETE",
            "/fields/authors/codename",
            &admin,
            Value::Null,
        )
        .await;

        // A draft: the person is told the same of both.
        let (of_hidden, events) = published(&s, (&admin, &namer), &hidden).await;
        is_one_event(&events, "authz_fail", MAY_NOT);
        assert_eq!(
            (of_hidden.0, &of_hidden.1),
            (403, &json!("PERMISSION_DENIED"))
        );
        let (of_deleted, events) = published(&s, (&admin, &namer), &deleted).await;
        is_one_event(&events, "input_validation_fail", DELETED);
        assert_eq!(of_deleted, of_hidden);

        // No field is hidden from an administrator, who is told that one was deleted.
        let (told, events) = published(&s, (&admin, &admin), &deleted).await;
        is_one_event(&events, "input_validation_fail", DELETED);
        assert_eq!((told.0, &told.1), (400, &json!("INVALID_BODY")));
        let said = told.2.as_str().unwrap_or_default();
        assert!(
            said.contains("deleted since") && !said.contains("codename"),
            "{said}"
        );

        // A version: a field that the person may not write, and one that was deleted, is left out of what is put back, so nothing is refused.
        for (who, author) in [(&namer, &hidden), (&namer, &deleted), (&admin, &deleted)] {
            let restore = format!("{author}/revisions/1/restore");
            let (told, events) = posted(&s, who, (&restore, Value::Null)).await;
            assert_eq!((told.0, events), (200, vec![]), "{author}: {told:?}");
        }
    })
    .await;
}
