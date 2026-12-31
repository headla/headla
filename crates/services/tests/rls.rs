//! Row-level security on direct SQL, run as the request's database role.

#[path = "rls/attached_policies.rs"]
mod attached_policies;
#[path = "rls/based_roles.rs"]
mod based_roles;
mod collections_common;
#[path = "rls/ids.rs"]
mod ids;
#[path = "rls/now_offset.rs"]
mod now_offset;
#[path = "rls/rebuilds.rs"]
mod rebuilds;
mod request_sql_common;

use collections_common::collection_of;
use headla_core::{Caller, Query};
use headla_db::{Db, DbConfig, REQUEST_LIMIT};
use headla_services::{OwnSession, UserPatch};
use headla_testkit::AUTHOR_PW;
use headla_testkit::{with_env, Env};
use request_sql_common::count_as;
use serde_json::{json, Value};

async fn insert_as(env: &Env, caller: &Caller, sql: &'static str) -> Result<u64, String> {
    let mut tx = env.db.request_tx(caller).await.map_err(|e| e.to_string())?;
    let n = sqlx::query(sql)
        .execute(&mut *tx)
        .await
        .map(|r| r.rows_affected())
        .map_err(|e| e.to_string());
    let _ = tx.rollback().await;
    n
}

#[tokio::test]
async fn direct_sql_sees_only_allowed_rows() {
    with_env(true, |env| async move {
        let all = count_as(&env, &Caller::system(None), "SELECT count(*) FROM articles").await;
        assert_eq!(all, Ok(6));
        let anon = count_as(&env, &Caller::anon(), "SELECT count(*) FROM articles").await;
        assert_eq!(anon, Ok(3), "anon: published only");
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let mine = count_as(&env, &author, "SELECT count(*) FROM articles").await;
        assert_eq!(mine, Ok(4), "author: published plus own");
        // Issue #576: a person and an API token of a role without grants read what the public reads, by direct SQL too.
        let person = Caller {
            user: Some("018f0000-0000-7000-8000-0000000005f6".into()),
            roles: vec![headla_core::AUTHENTICATED_ROLE.into()],
            ..Caller::anon()
        };
        let token = Caller {
            user: None,
            token: Some("t1".into()),
            roles: vec!["a-role-without-grants".into()],
            ..Caller::anon()
        };
        for who in [&person, &token] {
            let read = count_as(&env, who, "SELECT count(*) FROM articles").await;
            assert_eq!(read, Ok(3), "{:?}: published only", who.roles);
        }
        let users = count_as(&env, &Caller::anon(), "SELECT count(*) FROM headla_users").await;
        assert!(
            users.is_err(),
            "system tables are not readable by the request roles"
        );
    })
    .await;
}

/// Turn the editor's read grant on articles on (`on`) or off in `env`, the way the roles page does.
async fn flip_grant(env: &Env, on: bool) -> Result<(), String> {
    let effect = on.then_some("allow");
    let sys = Caller::system(None);
    let roles = &env.services.roles;
    let done = roles.set_grant("editor", "articles", "select", effect, None, &sys);
    done.await.map(|_| ()).map_err(|e| e.to_string())
}

/// The project in `schema` starts again: it connects, which writes the `auth` functions every project of the database shares.
async fn restart(schema: &str) -> Result<(), String> {
    let cfg = DbConfig {
        database_url: headla_testkit::database_url(),
        pg_schema: Some(schema.into()),
        ca_file: std::env::var("DATABASE_CA_FILE").ok(),
        request_limit: REQUEST_LIMIT,
    };
    let (db, _, guard) = Db::connect(&cfg).await.map_err(|e| e.to_string())?;
    guard.release().await;
    db.pool.close().await;
    Ok(())
}

// Issue #571. The closest test is `direct_sql_sees_only_allowed_rows` above; it works in one project, and this case needs
// two projects that rebuild their row policies at the same moment, while a project starts again, many times over.
#[tokio::test]
async fn two_projects_that_change_grants_at_once_never_deadlock() {
    with_env(true, |a| async move {
        with_env(true, |b| async move {
            for round in 0..100 {
                let on = round % 2 == 0;
                let all = tokio::join!(flip_grant(&a, on), flip_grant(&b, !on), restart(&a.schema));
                assert_eq!(all, (Ok(()), Ok(()), Ok(())), "round {round}");
            }
            let author = b.caller("author@example.com", AUTHOR_PW).await.unwrap();
            let mine = count_as(&b, &author, "SELECT count(*) FROM articles").await;
            assert_eq!(mine, Ok(4), "the policies still filter after the changes");
        })
        .await;
    })
    .await;
}

#[tokio::test]
async fn check_expressions_block_foreign_rows() {
    with_env(true, |env| async move {
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let foreign = "INSERT INTO articles (status, title, slug, author) VALUES ('draft', 'x', 'direct-x', 2)";
        let refused = insert_as(&env, &author, foreign).await;
        assert!(refused.unwrap_err().contains("row-level security"));
        let own = "INSERT INTO articles (status, title, slug, author) VALUES ('draft', 'y', 'direct-y', 1)";
        assert_eq!(insert_as(&env, &author, own).await, Ok(1));
        let anon = insert_as(&env, &Caller::anon(), own).await;
        assert!(anon.is_err(), "anon has no insert grant");
    })
    .await;
}

/// Issue #1138: tickets of `author@` (two), `editor@` (one) and nobody (one). The author role and the public may read those whose
/// `contact_email` is, by `op`, the email of the signed-in person, and the author role may add only such tickets. The demo articles of
/// `direct_sql_sees_only_allowed_rows` cannot serve: the public reads the published ones whatever a rule says.
async fn tickets(env: &Env, op: &str) {
    tickets_of(env, "email", op).await;
}

/// [`tickets`], where the rules compare with the field `named` of the person.
async fn tickets_of(env: &Env, named: &str, op: &str) {
    let sys = Caller::system(None);
    let new = collection_of("tickets", "number", "contact_email", false);
    env.services
        .schema
        .create_collection(new, &sys)
        .await
        .unwrap();
    let roles = &env.services.roles;
    let rule = json!({"contact_email": {op: {"_fn": "auth.person", "field": named}}});
    for (role, privilege, part) in [
        ("author", "select", "using"),
        ("anon", "select", "using"),
        ("author", "insert", "check"),
    ] {
        let grant = roles.set_grant(role, "tickets", privilege, Some("allow"), None, &sys);
        grant.await.unwrap();
        let body = json!({"role": role, "collection": "tickets", "privilege": privilege, "name": "own", part: rule});
        roles.save_row_policy(None, &body, &sys).await.unwrap();
    }
    let rows = "INSERT INTO tickets (contact_email) VALUES ('author@example.com'), ('author@example.com'), ('editor@example.com'), (NULL)";
    sqlx::query(rows).execute(&env.db.pool).await.unwrap();
}

const TICKETS: &str = "SELECT count(*) FROM tickets";

#[tokio::test]
async fn a_person_sees_only_rows_with_their_email() {
    with_env(true, |env| async move {
        tickets(&env, "_eq").await;
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        assert_eq!(count_as(&env, &author, TICKETS).await, Ok(2));
        let theirs = "SELECT count(*) FROM tickets WHERE contact_email = 'author@example.com'";
        assert_eq!(count_as(&env, &author, theirs).await, Ok(2));
    })
    .await;
}

/// The callers who are no person: an API token of the author role that the author made, and a visitor.
async fn no_person(env: &Env) -> [Caller; 2] {
    let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
    let token = Caller {
        token: Some("t1".into()),
        token_person: author.user.clone(),
        user: None,
        ..author
    };
    [token, Caller::anon()]
}

#[tokio::test]
async fn an_api_token_matches_no_row() {
    with_env(true, |env| async move {
        tickets(&env, "_eq").await;
        let [token, _] = no_person(&env).await;
        assert_eq!(count_as(&env, &token, TICKETS).await, Ok(0));
    })
    .await;
}

#[tokio::test]
async fn an_anonymous_caller_matches_no_row() {
    with_env(true, |env| async move {
        tickets(&env, "_eq").await;
        let [_, anon] = no_person(&env).await;
        assert_eq!(count_as(&env, &anon, TICKETS).await, Ok(0));
    })
    .await;
}

/// A negation is true for a null in general; here no value means no person, and nothing matches, the ticket without an email neither. A
/// separate test: `tickets` makes one rule.
#[tokio::test]
async fn a_rule_that_excludes_the_person_shows_nothing_to_a_caller_who_is_none() {
    for op in ["_neq", "_not_in", "_not_contains", "_neq_any_case"] {
        with_env(true, |env| async move {
            tickets(&env, op).await;
            for who in no_person(&env).await {
                assert_eq!(count_as(&env, &who, TICKETS).await, Ok(0), "{op} {who:?}");
            }
            let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
            assert_eq!(count_as(&env, &author, TICKETS).await, Ok(2), "{op}");
        })
        .await;
    }
}

/// Issue #1175. Closest test: `a_rule_that_excludes_the_person_shows_nothing_to_a_caller_who_is_none` above, whose callers are no person.
/// Here a signed-in person has the field, and it is empty, as is the field of one ticket.
#[tokio::test]
async fn a_person_with_an_empty_name_matches_no_row() {
    for (named, op) in [("first_name", "_eq"), ("last_name", "_neq")] {
        with_env(true, |env| async move {
            tickets_of(&env, named, op).await;
            let rows = "INSERT INTO tickets (contact_email) VALUES (''), ('Ann')";
            sqlx::query(rows).execute(&env.db.pool).await.unwrap();
            let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
            let id = author.user.clone().unwrap();
            // Of the six tickets one is Ann's, and the five others are not.
            let with_a_name = if op == "_eq" { 1 } else { 5 };
            for (name, seen) in [("Ann", with_a_name), ("", 0)] {
                let patch = UserPatch {
                    first_name: Some(name.into()),
                    last_name: Some(name.into()),
                    ..Default::default()
                };
                let changed = env.services.users.update(&id, &patch, &author).await;
                assert!(changed.is_ok(), "{changed:?}");
                let read = count_as(&env, &author, TICKETS).await;
                assert_eq!(read, Ok(seen), "{named} {op} {name:?}");
            }
        })
        .await;
    }
}

/// Through the item service too, whose list is cached for the caller: the change of the email ends the cached list.
#[tokio::test]
async fn a_changed_email_takes_effect_on_the_next_request() {
    with_env(true, |env| async move {
        tickets(&env, "_eq").await;
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let (items, all) = (&env.services.items, Query::default());
        let listed = |data: Value| data.as_array().map(Vec::len);
        let (before, _) = items.list("tickets", &all, &author).await.unwrap();
        assert_eq!(listed(before), Some(2));
        let id = author.user.clone().unwrap();
        for (email, rows) in [("moved@example.com", 0), ("author@example.com", 2)] {
            let patch = UserPatch {
                email: Some(email.into()),
                ..Default::default()
            };
            let sys = Caller::system(None);
            let changed = env.services.users.update(&id, &patch, &sys).await;
            assert_eq!(changed.unwrap(), OwnSession::Kept);
            assert_eq!(count_as(&env, &author, TICKETS).await, Ok(rows));
            let (after, _) = items.list("tickets", &all, &author).await.unwrap();
            assert_eq!(listed(after), Some(rows as usize), "{email}");
        }
    })
    .await;
}

/// Closest test: `check_expressions_block_foreign_rows` above, about the articles and the author rule of the demo; this needs `tickets`.
#[tokio::test]
async fn a_check_rule_with_auth_person_refuses_a_foreign_row() {
    with_env(true, |env| async move {
        tickets(&env, "_eq").await;
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        for foreign in [
            "INSERT INTO tickets (contact_email) VALUES ('editor@example.com')",
            "INSERT INTO tickets (contact_email) VALUES (NULL)",
        ] {
            let refused = insert_as(&env, &author, foreign).await;
            assert!(refused.unwrap_err().contains("row-level security"));
        }
        let own = "INSERT INTO tickets (contact_email) VALUES ('author@example.com')";
        assert_eq!(insert_as(&env, &author, own).await, Ok(1));
    })
    .await;
}
