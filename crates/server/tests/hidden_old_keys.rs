//! What a caller may not read does not exist for the caller, also under its old key (issue #1429; OWASP ASVS 5.0 V8.2.3): while the old key of
//! a renamed field or collection still works, a caller who may not use it gets the answer of a key that never existed: the same status,
//! the same headers and the same body, apart from the name that was sent.
//!
//! The closest test is `a_hidden_column_and_a_missing_one_get_the_same_answer_wherever_a_read_names_one` in `hidden_columns.rs`. It cannot be
//! extended: these answers need a rename first, and are compared with their headers, and that file would pass 300 lines. What the log
//! says is in `security_events_business.rs`, whose tests take turns with it.

mod common;

use common::api::{as_admin, ok};
use common::edge::{edge, via};
use common::hidden::{asked, clerk};
use common::{code, send, send_via, Answer, Services};
use headla_testkit::{with_env, Env};
use serde_json::{json, Value};

/// Every place of a read that names a field, with `{}` for the name. The public role reads the authors without `contact`, once `email`.
const READS: [&str; 18] = [
    "/items/authors?fields={}",
    "/items/authors?fields=name,{}",
    "/items/authors?fields[]={}",
    "/items/authors/1?fields=name,{}",
    "/items/authors?sort={}",
    "/items/authors?sort=name,-{}",
    "/items/authors?sort[]={}",
    "/items/authors?filter[{}][_eq]=x",
    "/items/authors?filter[_or][0][{}][_eq]=x",
    "/items/authors?filter={\"_and\":[{\"name\":\"x\"},{\"{}\":{\"_eq\":\"x\"}}]}",
    "/items/authors?aggregate[max]={}",
    "/items/authors?aggregate={\"count\":\"*\",\"countDistinct\":[\"{}\"]}",
    "/items/articles?fields=title,author.{}",
    "/items/articles?sort=-author.{}",
    "/items/articles?filter[author][{}][_eq]=x",
    "/items/articles?filter={\"author\":{\"{}\":{\"_eq\":\"x\"}}}",
    "/items/articles?aggregate[max]=author.{}",
    "/fields/authors/{}",
];

/// All an answer tells: its status, its headers (without the reference, which differs for every request) and its body, with `name` written
/// as `{}`.
async fn told(
    s: &Services,
    who: Option<&str>,
    request: (&str, &str, &str),
    name: &str,
) -> (u16, Vec<(String, String)>, String) {
    let mut a = asked(s, who, request, name).await;
    // The length counts the letters of the name that was sent.
    let differs = ["x-request-id", "content-length"];
    a.headers.retain(|(n, _)| !differs.contains(&n.as_str()));
    (a.status, a.headers, a.body.to_string().replace(name, "{}"))
}

/// The answers to `request` with the old key and with a key that never existed are the same and say nothing of the new key.
async fn same_as_missing(
    s: &Services,
    who: Option<&str>,
    request: (&str, &str, &str),
    (old, new): (&str, &str),
) -> u16 {
    let hidden = told(s, who, request, old).await;
    assert_eq!(hidden, told(s, who, request, "nope").await, "{request:?}");
    assert!(!hidden.2.contains(new), "{request:?}: {}", hidden.2);
    let notice = |(n, _): &(String, String)| n == "deprecation" || n == "sunset";
    assert!(!hidden.1.iter().any(notice), "{request:?}");
    hidden.0
}

/// `authors.email` is called `contact` now, and its old key still works; the token of the administrator, and that of a person who holds
/// `grants` on the authors.
async fn renamed(env: &Env, grants: &[(&str, &[&str])]) -> (Services, String, String) {
    let (s, admin) = as_admin(env).await;
    let rename = json!({"to": "contact", "alias_days": 30});
    ok(&s, "POST", "/fields/authors/email/rename", &admin, rename).await;
    let token = clerk(&s, &admin, grants).await;
    (s, admin, token)
}

/// Does the answer carry the notice of an old key?
fn noticed(a: &Answer) -> bool {
    a.first("deprecation").starts_with('@') && a.first("sunset").ends_with("GMT")
}

#[tokio::test]
async fn the_old_key_of_a_hidden_field_answers_as_a_missing_one() {
    with_env(true, |env| async move {
        let names: &[(&str, &[&str])] = &[("insert", &["name"]), ("update", &["name"])];
        let (s, admin, clerk) = renamed(&env, names).await;
        let field = ("email", "contact");
        for uri in READS {
            for who in [None, Some(clerk.as_str())] {
                same_as_missing(&s, who, ("GET", uri, ""), field).await;
            }
        }
        for (method, uri) in [("PATCH", "/items/authors/1"), ("POST", "/items/authors")] {
            for body in [r#"{"{}": "x"}"#, r#"{"name": "N", "{}": "x"}"#] {
                let status = same_as_missing(&s, Some(&clerk), (method, uri, body), field).await;
                assert_eq!(status, 400, "{method} {body}");
            }
        }
        // Who may read the field gets the answer of the new key, and the notice.
        for uri in [
            "/items/authors?fields=email",
            "/items/authors?sort=email",
            "/items/authors?filter[email][_not_null]=true",
            "/items/authors?aggregate[max]=email",
            "/items/articles?sort=author.email",
            "/fields/authors/email",
        ] {
            let a = send(&s, "GET", uri, Some(&admin), Value::Null).await;
            assert_eq!((a.status, noticed(&a)), (200, true), "{uri}: {}", a.body);
        }
    })
    .await;
}

/// A field that may be written and not read: a write by its old key works, a read by it is told what a missing key is told.
#[tokio::test]
async fn an_old_key_works_for_what_the_caller_may_do_with_the_field() {
    with_env(true, |env| async move {
        let grants: &[(&str, &[&str])] = &[("update", &["contact"]), ("insert", &["name"])];
        let (s, _, clerk) = renamed(&env, grants).await;
        let who = Some(clerk.as_str());
        let body = json!({"email": "new@example.com"});
        let write = send(&s, "PATCH", "/items/authors/1", who, body).await;
        assert_eq!(
            (write.status, noticed(&write)),
            (200, true),
            "{}",
            write.body
        );
        let sort = ("GET", "/items/authors?sort={}", "");
        let status = same_as_missing(&s, who, sort, ("email", "contact")).await;
        assert_eq!(status, 400);
        // Who may change the field may not fill it in for a new author, so a create does not know its old key.
        for (uri, body) in [
            ("/items/authors", r#"{"name": "N", "{}": "x"}"#),
            ("/items/authors", r#"[{"name": "N"}, {"{}": "x"}]"#),
        ] {
            let create = ("POST", uri, body);
            let status = same_as_missing(&s, who, create, ("email", "contact")).await;
            assert_eq!(status, 400, "{body}");
        }
    })
    .await;
}

/// The one item of a single-item collection is made by the first `PATCH`, so the right to fill a field in is enough to name it by its old
/// key there. The closest test is the one above: it cannot be extended, because its collection holds items and is no single-item one.
#[tokio::test]
async fn an_old_key_works_for_who_may_only_make_the_item_of_a_single_item_collection() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let token = clerk(&s, &admin, &[]).await;
        let who = Some(token.as_str());
        let role = clerks(&s, &admin).await;
        let fields = json!([{"field": "motto", "type": "string"}, {"field": "secret", "type": "string"}]);
        let made = json!({"collection": "imprint", "meta": {"is_single": true}, "fields": fields});
        ok(&s, "POST", "/collections", &admin, made).await;
        for (old, new) in [("motto", "slogan"), ("secret", "hidden")] {
            let rename = json!({"to": new, "alias_days": 30});
            let uri = format!("/fields/imprint/{old}/rename");
            ok(&s, "POST", &uri, &admin, rename).await;
        }
        for (privilege, column) in [("insert", "slogan"), ("select", "id")] {
            let grant = json!({"role": role, "collection": "imprint", "privilege": privilege, "columns": [column]});
            ok(&s, "POST", "/permissions", &admin, grant).await;
        }
        let hidden = ("PATCH", "/items/imprint", r#"{"{}": "x"}"#);
        let status = same_as_missing(&s, who, hidden, ("secret", "hidden")).await;
        assert_eq!(status, 400);
        let body = json!({"motto": "First"});
        let first = send(&s, "PATCH", "/items/imprint", who, body).await;
        assert_eq!(
            (first.status, noticed(&first)),
            (200, true),
            "{}",
            first.body
        );
        let item = ok(&s, "GET", "/items/imprint", &admin, Value::Null).await;
        assert_eq!(item["slogan"], "First");
    })
    .await;
}

/// The id of the role that `clerk` makes.
async fn clerks(s: &Services, admin: &str) -> Value {
    let roles = ok(s, "GET", "/roles", admin, Value::Null).await;
    let made = |r: &&Value| r["name"] == "Clerks";
    let found = roles.as_array().and_then(|all| all.iter().find(made));
    found.expect("the role")["id"].clone()
}

/// A right to change the model is no right to read it: only the request that makes that change knows the old key of a hidden field.
#[tokio::test]
async fn a_right_to_change_the_model_does_not_tell_what_an_old_key_became() {
    with_env(true, |env| async move {
        let (s, admin, clerk) = renamed(&env, &[]).await;
        let role = clerks(&s, &admin).await;
        let key = ("email", "contact");
        let field = "/fields/authors/{}";
        let change = r#"{"meta": {"note": "x"}}"#;
        let changes = [
            ("update", ("PATCH", field, change)),
            (
                "update",
                ("POST", "/fields/authors/{}/rename", r#"{"to": "mail"}"#),
            ),
            ("delete", ("DELETE", field, "")),
        ];
        for held in ["insert", "update", "delete"] {
            let grant = json!({"role": role, "collection": "headla:schema", "privilege": held});
            let made = ok(&s, "POST", "/permissions", &admin, grant).await;
            for (_, request) in changes.iter().filter(|(needed, _)| *needed != held) {
                let status = same_as_missing(&s, Some(&clerk), *request, key).await;
                assert_eq!(status, 403, "{held}: {request:?}");
            }
            let status = same_as_missing(&s, Some(&clerk), ("GET", field, ""), key).await;
            assert_eq!(status, 403, "{held}");
            if held == "update" {
                let a = asked(&s, Some(&clerk), ("PATCH", field, change), key.0).await;
                assert_eq!((a.status, noticed(&a)), (204, true), "{}", a.body);
            }
            let grant = format!("/permissions/{}", made["id"]);
            ok(&s, "DELETE", &grant, &admin, Value::Null).await;
        }
    })
    .await;
}

/// The old key of a collection the caller may do nothing with: the refusal names the address that was sent, not the new one.
#[tokio::test]
async fn the_old_key_of_a_hidden_collection_answers_as_a_missing_one() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let made = json!({"collection": "ledger", "fields": [{"field": "sum", "type": "string"}]});
        ok(&s, "POST", "/collections", &admin, made).await;
        let rename = json!({"to": "accounts", "alias_days": 30});
        ok(&s, "POST", "/collections/ledger/rename", &admin, rename).await;
        for (method, uri) in [
            ("GET", "/items/{}"),
            ("GET", "/items/{}/1"),
            ("POST", "/items/{}"),
            ("GET", "/collections/{}"),
            ("GET", "/fields/{}"),
            ("GET", "/fields/{}/sum"),
            ("DELETE", "/collections/{}"),
            ("OPTIONS", "/items/{}"),
        ] {
            let key = ("ledger", "accounts");
            same_as_missing(&s, None, (method, uri, r#"{"sum": "1"}"#), key).await;
        }
        let seen = send(&s, "GET", "/items/ledger", Some(&admin), Value::Null).await;
        assert_eq!((seen.status, noticed(&seen)), (200, true), "{}", seen.body);
    })
    .await;
}

/// A request that names an old key is counted once, and refused over the limit whatever it names, before its token is read.
#[tokio::test]
async fn a_request_with_an_old_key_counts_once_for_the_rate_limit() {
    with_env(true, |env| async move {
        let (s, _, _) = renamed(&env, &[]).await;
        let limited = edge(&s, "", (3, 3), 6_000);
        let peer = via(&limited, "203.0.113.9:5000");
        let mut statuses = vec![];
        for _ in 0..4 {
            let read = ("GET", "/items/authors?fields=email");
            let a = send_via(&s, &peer, read, (None, Value::Null), &[]).await;
            statuses.push(a.status);
        }
        assert_eq!(statuses, [200, 200, 200, 429]);
        let bad = (Some("not-a-token"), Value::Null);
        let read = ("GET", "/items/authors?sort=email");
        let refused = send_via(&s, &peer, read, bad, &[]).await;
        assert_eq!(
            (refused.status, code(&refused)),
            (429, json!("TOO_MANY_ATTEMPTS"))
        );
    })
    .await;
}
