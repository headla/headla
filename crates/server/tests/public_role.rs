//! Issue #576, through the real router and PostgreSQL: a signed-in person also holds the read grants of the public role, so
//! signing in never takes rights away, and the public role cannot hold a deny. Issue #744: only its read grants, and
//! `auth.roles()` stays the caller's own roles.
//!
//! Closest existing test: `a_token_reads_under_its_role_and_its_row_policies` in `api_tokens.rs`. It is extended for the token
//! case; these cases are about a person and the permissions API, which that file (API tokens, close to its size limit) does not hold.

mod common;

use common::{send, token, Services};
use headla_core::{Caller, ANON_ROLE};
use headla_services::NewUser;
use headla_testkit::with_env;
use headla_testkit::ADMIN_PW;
use serde_json::{json, Value};
use std::sync::Arc;

/// A person whose only role has no grant, made through the services; returns their token.
async fn person_without_grants(s: &Services) -> String {
    let admin = Caller::system(None);
    let role = s
        .roles
        .create("Nothing", "", &admin)
        .await
        .unwrap_or_default();
    let (email, pw) = ("nothing@example.com", "a person with no grants 7713");
    let new = NewUser {
        email: email.into(),
        password: pw.into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: vec![role],
    };
    let made = s.users.create(new, &admin).await;
    assert!(made.is_ok(), "{made:?}");
    token(s, email, pw).await
}

#[tokio::test]
async fn a_person_without_grants_reads_what_the_public_reads() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let person = person_without_grants(&s).await;
        let uri = "/items/articles?limit=-1&fields=id,status";
        let public = send(&s, "GET", uri, None, Value::Null).await;
        let list = send(&s, "GET", uri, Some(&person), Value::Null).await;
        assert_eq!((public.status, list.status), (200, 200), "{}", list.body);
        assert_eq!(list.body["data"], public.body["data"]);
        let rows = list.body["data"].as_array().cloned().unwrap_or_default();
        assert!(!rows.is_empty() && rows.iter().all(|r| r["status"] == "published"));
        let one = format!("/items/articles/{}", rows[0]["id"]);
        let read = send(&s, "GET", &one, Some(&person), Value::Null).await;
        assert_eq!(read.status, 200, "{}", read.body);
        // Only the grants of the public role: nothing it may not do.
        let edit = send(&s, "PATCH", &one, Some(&person), json!({"title": "x"})).await;
        assert_eq!(edit.status, 403, "{}", edit.body);
        only_the_public_reads(&s, &person).await;
        a_visitor_gives_no_number_key(&s).await;
        roles_filter_sees_own_roles(&s, &person, &one).await;
    })
    .await;
}

/// Issue #744: the person holds the public read grants and `GET /permissions` lists them, but not the public insert grant.
async fn only_the_public_reads(s: &Services, person: &str) {
    let sys = Caller::system(None);
    let added = s
        .roles
        .set_grant(ANON_ROLE, "articles", "insert", Some("allow"), None, &sys)
        .await;
    assert!(added.is_ok(), "{added:?}");
    let new = json!({"title": "From a person", "status": "draft"});
    let insert = send(s, "POST", "/items/articles", Some(person), new).await;
    assert_eq!(insert.status, 403, "{}", insert.body);
    let listed = send(s, "GET", "/permissions", Some(person), Value::Null).await;
    assert_eq!(listed.status, 200, "{}", listed.body);
    let grants = listed.body["data"].as_array().cloned().unwrap_or_default();
    let public = |privilege: &str| {
        grants.iter().any(|g| {
            g["role"] == ANON_ROLE && g["collection"] == "articles" && g["privilege"] == privilege
        })
    };
    assert!(public("select") && !public("insert"), "{}", listed.body);
}

/// Issue #1851: a visitor who may add articles gives none of them a number key, alone or in a list, and is told why at `id`.
async fn a_visitor_gives_no_number_key(s: &Services) {
    let new = json!({"id": i64::MAX, "title": "Mine", "status": "draft"});
    for body in [new.clone(), json!([new])] {
        let r = send(s, "POST", "/items/articles", None, body).await;
        assert_eq!(r.status, 400, "{}", r.body);
        assert_eq!(r.body["code"], "VALIDATION_FAILED", "{}", r.body);
        let why = &r.body["errors"][0];
        assert_eq!(why["field"], "id", "{why}");
        assert_eq!(why["code"], "ADMINISTRATOR_ONLY", "{why}");
    }
}

/// Issue #744: `auth.roles()` in a filter is the caller's own roles, so a row valued with the public role stays for a person.
async fn roles_filter_sees_own_roles(s: &Services, person: &str, one: &str) {
    let admin = token(s, "admin@example.com", ADMIN_PW).await;
    let named = send(s, "PATCH", one, Some(&admin), json!({"title": ANON_ROLE})).await;
    assert_eq!(named.status, 200, "{}", named.body);
    let filter = "%7B%22title%22%3A%7B%22_not_in%22%3A%7B%22_fn%22%3A%22auth.roles%22%7D%7D%7D";
    let uri = format!("/items/articles?limit=-1&fields=id,title&filter={filter}");
    let titled = |body: &Value| {
        body["data"]
            .as_array()
            .is_some_and(|r| r.iter().any(|x| x["title"] == ANON_ROLE))
    };
    let mine = send(s, "GET", &uri, Some(person), Value::Null).await;
    assert_eq!(mine.status, 200, "{}", mine.body);
    assert!(titled(&mine.body), "{}", mine.body);
    let public = send(s, "GET", &uri, None, Value::Null).await;
    assert!(
        public.status == 200 && !titled(&public.body),
        "{}",
        public.body
    );
}

#[tokio::test]
async fn the_public_role_cannot_hold_a_deny() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = token(&s, "admin@example.com", ADMIN_PW).await;
        let stored = |pool: sqlx::PgPool| async move {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM headla_grants WHERE role_id = $1 AND effect = 'deny'")
                .bind(ANON_ROLE)
                .fetch_one(&pool)
                .await
                .unwrap_or(-1)
        };
        let deny = json!({"role": ANON_ROLE, "collection": "articles", "privilege": "delete", "effect": "deny"});
        let r = send(&s, "POST", "/permissions", Some(&admin), deny).await;
        assert_eq!((r.status, r.body["code"].clone()), (400, json!("INVALID_BODY")), "{}", r.body);
        // The role named by its key is the same role.
        let by_key = json!({"role": "anon", "collection": "articles", "privilege": "select", "effect": "deny"});
        let r = send(&s, "POST", "/permissions", Some(&admin), by_key).await;
        assert_eq!(r.status, 400, "{}", r.body);
        assert_eq!(stored(env.db.pool.others.clone()).await, 0, "no deny is stored");
        // Its allows are still saved.
        let allow = json!({"role": ANON_ROLE, "collection": "articles", "privilege": "insert", "effect": "allow"});
        let r = send(&s, "POST", "/permissions", Some(&admin), allow).await;
        assert_eq!(r.status, 200, "{}", r.body);
    })
    .await;
}
