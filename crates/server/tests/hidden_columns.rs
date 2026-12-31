//! What a caller may not read does not exist for the caller (issue #1377; OWASP ASVS 5.0 V8.2.3): wherever a request can name a column, a
//! hidden one and a missing one get the same status and the same body, apart from the name that was sent. Only the log tells them apart.
//!
//! The closest test is `a_hidden_column_of_a_related_collection_cannot_be_filtered_sorted_or_aggregated` in `related_column_access.rs`. It
//! cannot be extended: that file is at the size limit, and it checks one status at a time, where these compare two whole answers.

mod common;

use common::api::{as_admin, ok};
use common::capture::capture;
use common::hidden::{asked, clerk};
use common::{access_token, send, Services};
use headla_testkit::{with_env, Env};
use serde_json::{json, Value};
use std::sync::Arc;

/// Every place of a read that names a column, with `{}` for the name. The public role of the demo reads the authors without `email`.
const PLACES: [&str; 24] = [
    "/items/authors?filter[{}][_eq]=x",
    "/items/authors?filter[{}]=x",
    "/items/authors?filter[{}][_no_such_operator]=x",
    "/items/authors?filter={\"_and\":[{\"_or\":[{\"name\":\"x\"},{\"{}\":{\"_eq\":\"x\"}}]}]}",
    "/items/authors?filter[{}][_eq]=x&sort=other",
    "/items/authors?sort={}",
    "/items/authors?sort=name,-{}",
    "/items/authors?sort=--{}",
    "/items/authors?sort={}&after=start",
    "/items/authors?aggregate[max]={}",
    "/items/authors?aggregate={\"count\":\"*\",\"countDistinct\":[\"{}\"]}",
    "/items/authors?fields={}",
    "/items/authors?fields=name,{}",
    "/items/authors/1?fields=name,{}",
    "/export/authors?filter[{}][_eq]=x",
    "/export/authors?sort={}",
    "/export/authors?fields={}",
    "/items/articles?filter[author][{}][_eq]=x",
    "/items/articles?filter={\"_or\":[{\"author\":{\"{}\":{\"_eq\":\"x\"}}}]}",
    "/items/articles?sort=author.{}",
    "/items/articles?sort=-author.{}",
    "/items/articles?aggregate[max]=author.{}",
    "/items/articles?fields=title,author.{}",
    "/export/articles?sort=author.{}",
];

/// The answer to `method` at `uri`: its status and its body, with `name` written as `{}` in both the address and the body.
async fn told(
    s: &Services,
    who: Option<&str>,
    request: (&str, &str, &str),
    name: &str,
) -> (u16, String) {
    let answer = asked(s, who, request, name).await;
    (answer.status, answer.body.to_string().replace(name, "{}"))
}

#[tokio::test]
async fn a_hidden_column_and_a_missing_one_get_the_same_answer_wherever_a_read_names_one() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        for place in PLACES {
            let read = ("GET", place, "");
            let hidden = told(&s, None, read, "email").await;
            assert_eq!(hidden, told(&s, None, read, "nope").await, "{place}");
            // A name in a filter, a sort or an aggregate is refused; one in `fields` is left out.
            let leaves_out = place.contains("fields=") && !place.starts_with("/export");
            let status = if leaves_out { 200 } else { hidden.0.max(400) };
            assert_eq!(hidden.0, status, "{place}: {}", hidden.1);
            assert!(!hidden.1.contains("permission to use"), "{}", hidden.1);
        }
    })
    .await;
}

/// The articles stay public and their authors do not: the collection a link leads to is hidden as a whole, its name included.
#[tokio::test]
async fn a_link_to_a_hidden_collection_tells_nothing_of_it() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let all = ok(&s, "GET", "/permissions", &admin, Value::Null).await;
        let public_read = |g: &&Value| {
            g["role"] == headla_core::ANON_ROLE
                && g["collection"] == "authors"
                && g["privilege"] == "select"
        };
        let grant = all.as_array().into_iter().flatten().find(public_read);
        let uri = format!("/permissions/{}", grant.unwrap()["id"]);
        assert_eq!(
            send(&s, "DELETE", &uri, Some(&admin), Value::Null)
                .await
                .status,
            204
        );
        for (place, status) in [
            ("/items/articles?filter[author][{}][_eq]=x", 400),
            ("/items/articles?sort=author.{}", 400),
            ("/items/articles?aggregate[max]=author.{}", 400),
            ("/items/articles?filter[author][_eq]=1", 403),
        ] {
            let read = ("GET", place, "");
            let hidden = told(&s, None, read, "name").await;
            assert_eq!(hidden, told(&s, None, read, "nope").await, "{place}");
            assert_eq!(hidden.0, status, "{place}: {}", hidden.1);
            assert!(!hidden.1.contains("authors"), "{}", hidden.1);
        }
    })
    .await;
}

/// The administrator's token, and that of a person who may add and change the `name` of an author, and who reads what the public reads: every column but `email`.
async fn namer(env: &Env) -> (Services, String, String) {
    let (s, admin) = as_admin(env).await;
    let names: [(&str, &[&str]); 2] = [("insert", &["name"]), ("update", &["name"])];
    let token = clerk(&s, &admin, &names).await;
    (s, admin, token)
}

#[tokio::test]
async fn a_write_names_a_refused_column_only_to_who_may_read_it() {
    with_env(true, |env| async move {
        let (s, _, token) = namer(&env).await;
        let who = Some(token.as_str());
        for (method, uri) in [("PATCH", "/items/authors/1"), ("POST", "/items/authors")] {
            for body in [r#"{"{}": "x"}"#, r#"{"name": "N", "{}": "x", "zzz": 1}"#] {
                let write = (method, uri, body);
                let hidden = told(&s, who, write, "email").await;
                assert_eq!(
                    hidden,
                    told(&s, who, write, "nope").await,
                    "{method} {body}"
                );
                assert_eq!(hidden.0, 400, "{method} {body}: {}", hidden.1);
            }
            let bio = send(&s, method, uri, who, json!({"bio": "x"})).await;
            assert_eq!(bio.status, 403, "{method}: {}", bio.body);
            let why = "You don't have permission to use field \"bio\" in \"authors\".";
            assert_eq!(bio.body["detail"], why, "{method}");
        }
        let good = send(&s, "PATCH", "/items/authors/1", who, json!({"name": "N"})).await;
        assert_eq!(good.status, 200, "{}", good.body);
    })
    .await;
}

/// ASVS V16.3.2: the refusal is still a failed authorization in the log, with the reason the answer does not give.
#[tokio::test]
async fn the_log_names_the_real_reason() {
    with_env(true, |env| async move {
        let (s, _, token) = namer(&env).await;
        let (sink, _guard) = capture().await;
        let reads = "/items/authors?sort={}";
        told(&s, None, ("GET", reads, ""), "email").await;
        let through = "/items/articles?filter[author][{}][_eq]=x";
        told(&s, None, ("GET", through, ""), "email").await;
        let write = ("PATCH", "/items/authors/1", r#"{"{}": "x"}"#);
        told(&s, Some(&token), write, "email").await;
        told(&s, None, ("GET", reads, ""), "nope").await;
        let events = sink.events();
        assert_eq!(events.len(), 4, "{events:?}");
        for hidden in &events[..3] {
            let reason =
                "reason=\"You don't have permission to use field \"email\" in \"authors\".\"";
            for want in ["event=authz_fail", "status=400", reason] {
                assert!(hidden.contains(want), "{want} missing in {hidden}");
            }
        }
        assert!(
            events[3].contains("event=input_validation_fail"),
            "{}",
            events[3]
        );
        assert!(!events[3].contains("reason="), "{}", events[3]);
    })
    .await;
}

/// The draft of somebody else may hold a column that the person who publishes it never named and may not know of.
#[tokio::test]
async fn publishing_a_draft_does_not_name_a_hidden_column_in_it() {
    with_env(true, |env| async move {
        let (s, admin, token) = namer(&env).await;
        let draft = "/items/authors/1/draft";
        for (field, told) in [("email", "Your role can't do this."), ("bio", "\"bio\"")] {
            let body = json!({field: "new@example.com"});
            let saved = ok(&s, "PATCH", draft, &admin, body).await;
            // Issue #1884: who may not read it is told that the draft holds more, and not what.
            let shown = ok(&s, "GET", draft, &token, Value::Null).await;
            let more = (field == "email").then_some(&Value::Bool(true));
            assert_eq!(shown.get("hidden"), more, "{shown}");
            assert_eq!(shown["data"].get("email"), None, "{shown}");
            let publish = "/items/authors/1/publish";
            let seen = json!({"version": saved["version"]});
            let refused = send(&s, "POST", publish, Some(&token), seen).await;
            assert_eq!(refused.status, 403, "{field}: {}", refused.body);
            let said = refused.body["detail"].as_str().unwrap_or_default();
            assert!(said.contains(told), "{field}: {said}");
            assert_eq!(
                send(&s, "DELETE", draft, Some(&admin), Value::Null)
                    .await
                    .status,
                204
            );
        }
    })
    .await;
}

/// Issue #1428. The closest test is `a_write_names_a_refused_column_only_to_who_may_read_it`: it sends the hidden column, and here the write
/// leaves it out, so the refusal is one of its value. It cannot be extended, because the model has to change first.
#[tokio::test]
async fn a_refused_value_of_a_hidden_column_is_named_in_the_log_only() {
    with_env(true, |env| async move {
        let (s, admin, token) = namer(&env).await;
        for (privilege, columns) in [("insert", json!(["name"])), ("select", Value::Null)] {
            let grant = json!({"role": "author", "collection": "authors", "privilege": privilege, "columns": columns});
            ok(&s, "POST", "/permissions", &admin, grant).await;
        }
        let author = access_token(&s, "author@example.com", headla_testkit::AUTHOR_PW).await;
        let needed = (
            "a value that your role may not see is missing",
            "input_validation_fail",
            "Not valid in \"authors\", in fields hidden from the caller: \"email\" (REQUIRED).",
        );
        let taken = (
            "a value that has to be unique is taken",
            "business_rule_fail",
            "The constraint \"authors_email_key\" refused a value.",
        );
        let same = json!({"required": false, "default_value": "taken-1428@example.com"});
        for (field, status, (says, event, reason)) in [
            (json!({"required": true}), 400, needed),
            (same, 409, taken),
        ] {
            ok(&s, "PATCH", "/fields/authors/email", &admin, field).await;
            let new = json!({"name": "N"});
            if status == 409 {
                ok(&s, "POST", "/items/authors", &admin, new.clone()).await;
            }
            let (sink, _guard) = capture().await;
            let told = send(&s, "POST", "/items/authors", Some(&token), new.clone()).await;
            assert_eq!(told.status, status, "{}", told.body);
            assert_eq!(told.body["errors"], json!([]), "{}", told.body);
            let said = told.body["detail"].as_str().unwrap_or_default();
            assert!(said.contains(says), "{said}");
            assert!(!told.body.to_string().contains("email"), "{}", told.body);
            let events = sink.events();
            for want in [format!("event={event}"), format!("reason=\"{reason}\"")] {
                assert!(events[0].contains(&want), "{want} missing in {}", events[0]);
            }
            let known = send(&s, "POST", "/items/authors", Some(&author), new).await;
            assert_eq!(known.status, status, "{}", known.body);
            if status == 400 {
                assert_eq!(known.body["errors"][0]["field"], "email");
            }
        }
    })
    .await;
}

/// Issue #1428. Closest test: `a_scheduled_change_has_the_preset_and_runs` in `headla-services`, which has no log to read. The reason that is
/// kept with a schedule is shown to people, and no request is there whose event could name the field.
#[tokio::test]
async fn a_scheduled_change_with_a_hidden_value_that_is_refused_names_it_in_the_log_only() {
    with_env(true, |env| async move {
        let (s, admin, token) = namer(&env).await;
        let made = ok(&s, "POST", "/items/authors", &admin, json!({"name": "A"})).await;
        let schedules = format!("/items/authors/{}/schedules", made["id"]);
        let change =
            json!({"run_at": "2030-06-01T00:00:00Z", "action": "change", "changes": {"name": "x"}});
        ok(&s, "POST", &schedules, &token, change).await;
        let rule = json!({"meta": {"rules": [{"action": "required", "when": "name == \"x\""}]}});
        ok(&s, "PATCH", "/fields/authors/email", &admin, rule).await;
        sqlx::query("UPDATE headla_schedules SET run_at = now() - interval '1 minute'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let (sink, _guard) = capture().await;
        assert_eq!(s.revisions.run_due().await.unwrap(), 1);
        let log = sink.text();
        let line = log
            .lines()
            .find(|l| l.contains("a scheduled change was refused"));
        assert!(
            line.is_some_and(|l| l.contains("\"email\"") && l.contains("collection=authors")),
            "{log}"
        );
        let kept = ok(&s, "GET", &schedules, &token, Value::Null)
            .await
            .to_string();
        assert!(
            kept.contains("a value that your role may not see") && !kept.contains("mail"),
            "{kept}"
        );
        // Which fields the reason speaks of is for the server only (issue #1568).
        assert!(!kept.contains("error_fields"), "{kept}");
    })
    .await;
}
