//! A request refused by a business rule is a security event (issue #115; OWASP ASVS 5.0.0 V16.3.3:
//! the application "logs attempts to bypass the security controls, such as input validation,
//! business logic, and anti-automation"; OWASP Logging Cheat Sheet, "Which events to log"). The
//! event is `business_rule_fail` with the request reference, the client, the actor, the route, the
//! status and the problem code, and never a value that was submitted.

mod common;

use common::api::{as_admin, as_admin_and_author, ok};
use common::capture::capture;
use common::hidden::{asked, clerk};
use common::{access_token, send, send_via, Answer, Services, Via};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

const PEER: &str = "203.0.113.7:4000";

async fn call(s: &Services, (method, uri): (&str, &str), token: &str, body: Value) -> (u16, Value) {
    let via = Via {
        edge: None,
        peer: Some(PEER),
    };
    let answer = send_via(s, &via, (method, uri), (Some(token), body), &[]).await;
    (answer.status, answer.body)
}

/// The only superuser is made to stop being one, and an email that is taken is used again: two 409s.
async fn refuse_two(s: &Services, admin: &str, id: &str) {
    // The only superuser stops being one: a rule that guards access to the whole project.
    let (status, body) = call(
        s,
        ("PATCH", &format!("/users/{id}")),
        admin,
        json!({"status": "suspended"}),
    )
    .await;
    assert_eq!(status, 409, "{body}");
    // An email that is taken, with a value that must not reach the log.
    let secret_email = "admin@example.com";
    let (status, _) = call(
        s,
        ("POST", "/users"),
        admin,
        json!({"email": secret_email, "password": "typed-value-S3CR3T-91 long enough", "roles": []}),
    )
    .await;
    assert_eq!(status, 409);
}

#[tokio::test]
async fn removing_the_last_superuser_and_a_taken_email_are_business_rule_events_with_no_values() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let (_, me) = call(&s, ("GET", "/users/me"), &admin, Value::Null).await;
        let id = me["data"]["id"].as_str().unwrap_or_default().to_string();
        let (sink, _guard) = capture().await;

        refuse_two(&s, &admin, &id).await;
        let events = sink.events();
        assert_eq!(events.len(), 2, "{events:?}");
        for line in &events {
            for want in [
                "event=business_rule_fail",
                "client=203.0.113.7",
                "status=409",
                "request=",
            ] {
                assert!(line.contains(want), "{want} missing in {line}");
            }
            assert!(!line.contains("actor=-"), "the actor is the person: {line}");
            assert!(
                !line.contains("request=-"),
                "the reference is there: {line}"
            );
        }
        assert!(
            events[0].contains(&format!("method=PATCH path=/users/{id}"))
                && events[0].contains("code=STATE_CONFLICT"),
            "{}",
            events[0]
        );
        assert!(
            events[1].contains("method=POST path=/users"),
            "{}",
            events[1]
        );
        let text = sink.text();
        assert!(
            !text.contains("S3CR3T") && !text.contains("admin@example.com"),
            "no submitted value is written: {text}"
        );
    })
    .await;
}

#[tokio::test]
async fn an_answer_that_is_not_a_business_rule_is_not_one_and_the_events_are_counted() {
    with_env(true, |env| async move {
        let (s, admin, author) = as_admin_and_author(&env).await;
        let counted = |body: &Value| body["data"]["business_rule_fail"].as_u64();
        let (_, before) = call(&s, ("GET", "/server/security-events"), &admin, Value::Null).await;
        let (sink, _guard) = capture().await;
        assert_eq!(
            call(&s, ("GET", "/items/authors/999999"), &admin, Value::Null)
                .await
                .0,
            404
        );
        assert_eq!(
            call(
                &s,
                ("PATCH", "/settings"),
                &author,
                json!({"project_name": "X"})
            )
            .await
            .0,
            403
        );
        assert!(
            sink.events()
                .iter()
                .all(|l| !l.contains("business_rule_fail")),
            "a 404 and a 403 are not business rules: {:?}",
            sink.events()
        );
        let (_, mine) = call(&s, ("GET", "/users/me"), &admin, Value::Null).await;
        let id = mine["data"]["id"].as_str().unwrap_or_default().to_string();
        let patch = json!({"status": "suspended"});
        call(&s, ("PATCH", &format!("/users/{id}")), &admin, patch).await;
        let (_, after) = call(&s, ("GET", "/server/security-events"), &admin, Value::Null).await;
        assert_eq!(
            counted(&after).unwrap_or(0),
            counted(&before).unwrap_or(0) + 1,
            "{after}"
        );
    })
    .await;
}

/// An article with a new writer and a changed one, both by the old key, sent by a person who may only fill that field in: the refusal of the
/// second is logged as what it is, although the first may use the key (issue #1604).
async fn a_key_one_item_may_use_and_another_may_not(s: &Services, admin: &str) -> Answer {
    let writers =
        json!({"kind": "m2m", "collection": "articles", "related": "authors", "alias": "writers"});
    ok(s, "POST", "/relations", admin, writers).await;
    let columns: [(&str, &[&str]); 2] = [("insert", &["name", "contact"]), ("update", &["name"])];
    let token = clerk(s, admin, &columns).await;
    let roles = ok(s, "GET", "/roles", admin, Value::Null).await;
    let mut roles = roles.as_array().into_iter().flatten();
    let role = roles
        .find(|r| r["name"] == "Clerks")
        .map(|r| r["id"].clone());
    let links = "articles_authors";
    for (collection, privilege) in [("articles", "update"), (links, "insert"), (links, "select")] {
        let grant = json!({"role": role, "collection": collection, "privilege": privilege});
        ok(s, "POST", "/permissions", admin, grant).await;
    }
    let new = |email: &str| json!({"name": "N", "email": email});
    let made = json!({"writers": {"create": [new("n@example.com")]}});
    let filled = send(s, "PATCH", "/items/articles/1", Some(&token), made).await;
    assert_eq!(filled.status, 200, "{}", filled.body);
    let both = json!({"writers": {
        "create": [new("m@example.com")],
        "update": [{"id": 1, "email": "x@example.com"}],
    }});
    send(s, "PATCH", "/items/articles/1", Some(&token), both).await
}

/// ASVS V16.3.2, issue #1429: the old key of a hidden field is refused as a missing one, and the log still says why. The closest test is
/// `the_log_names_the_real_reason` in `hidden_columns.rs`, which asks by the current key; every test here reads the log, so none that
/// does not can be the first to reach the log call beside this one.
#[tokio::test]
async fn the_log_names_the_hidden_field_behind_an_old_key() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let rename = json!({"to": "contact", "alias_days": 30});
        ok(&s, "POST", "/fields/authors/email/rename", &admin, rename).await;
        let (sink, _guard) = capture().await;
        // The last one is refused for another key than the withheld one, which `fields` only leaves out.
        for (uri, name) in [
            ("/items/authors?sort={}", "email"),
            ("/items/authors?sort={}", "nope"),
            ("/items/authors?fields=email&sort={}", "nope"),
        ] {
            let answer = asked(&s, None, ("GET", uri, ""), name).await;
            assert_eq!(answer.status, 400, "{}", answer.body);
        }
        let events = sink.events();
        assert_eq!(events.len(), 3, "{events:?}");
        let reason =
            "reason=\"You don't have permission to use field \"contact\" in \"authors\".\"";
        for want in ["event=authz_fail", "status=400", "actor=anonymous", reason] {
            assert!(events[0].contains(want), "{want} missing in {}", events[0]);
        }
        for other in &events[1..] {
            assert!(other.contains("event=input_validation_fail"), "{other}");
            assert!(!other.contains("reason="), "{other}");
        }
        let refused = a_key_one_item_may_use_and_another_may_not(&s, &admin).await;
        let said = refused.body.to_string();
        assert!(
            said.contains("email") && !said.contains("contact"),
            "{said}"
        );
        let events = sink.events();
        assert_eq!(events.len(), 4, "{events:?}");
        for want in ["event=authz_fail", reason] {
            assert!(events[3].contains(want), "{want} missing in {}", events[3]);
        }
    })
    .await;
}

/// Issue #1631: the look-up that an old key of a single-item collection needs is made before the router names the actor. The closest test is
/// the one above, whose old keys are read; here the table is gone, so the look-up itself is refused.
#[tokio::test]
async fn the_event_of_a_refused_look_up_names_the_actor() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let fields = json!([{"field": "motto", "type": "string"}]);
        let made = json!({"collection": "imprint", "meta": {"is_single": true}, "fields": fields});
        ok(&s, "POST", "/collections", &admin, made).await;
        let rename = json!({"to": "colophon", "alias_days": 30});
        ok(&s, "POST", "/collections/imprint/rename", &admin, rename).await;
        let me = ok(&s, "GET", "/users/me", &admin, Value::Null).await;
        let actor = format!("actor={} ", me["id"].as_str().expect("an id"));
        env.beside("DROP TABLE colophon").await;
        let (sink, _guard) = capture().await;
        for key in ["imprint", "colophon"] {
            let uri = format!("/items/{key}");
            let answer = send(&s, "PATCH", &uri, Some(&admin), json!({"motto": "x"})).await;
            assert_eq!(answer.status, 403, "{key}: {}", answer.body);
        }
        let events = sink.events();
        assert_eq!(events.len(), 2, "{events:?}");
        for line in &events {
            for want in ["event=authz_fail", actor.as_str()] {
                assert!(line.contains(want), "{want} missing in {line}");
            }
        }
    })
    .await;
}

/// Issue #1678: a request whose first read of the old keys fails works, so only the log tells the operator of the failure. The closest test
/// is the one above. It cannot be extended: its look-up of the item fails, and here the read of the model does, once.
#[tokio::test]
async fn a_read_of_the_old_keys_that_works_the_second_time_is_logged() {
    with_env(true, |env| async move {
        let (services, reads) = env.services_with_failing_reads();
        let s = Arc::new(services);
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let (sink, _guard) = capture().await;
        for (failures, lines) in [(0, 0), (1, 1)] {
            reads.fail(0, failures);
            let answer = send(&s, "GET", "/items/articles", Some(&admin), Value::Null).await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            assert_eq!(reads.left(), 0);
            let text = sink.text();
            let told = text.lines().filter(|l| l.contains("old keys"));
            let told: Vec<_> = told.collect();
            assert_eq!(told.len(), lines, "{text}");
            for line in told {
                assert!(
                    line.contains("WARN") && line.contains("the test made this read fail"),
                    "{line}"
                );
            }
        }
    })
    .await;
}
