//! What every kind of caller may do in the demo project equals the two copies recorded in this folder (issue #1091), so a
//! change to any permission shows as a changed line that a person reads.
//!
//! * `demo_permissions.golden.txt`: one line for each caller, area (a collection or a system area) and privilege. It holds the
//!   server's answer and the columns, and for a collection what PostgreSQL lets the caller do by direct SQL.
//! * `demo_policies.golden.txt`: the row-level security policies of the demo project, in the order they are made.
//!
//! A role is named by its key, never by its id. The demo project has no files, so the test adds two (one of the author, one of
//! the administrator): without them every count of `files` would be 0. To record both copies again after a deliberate change
//! run `cargo test -p headla-services --test permissions_recorded -- --ignored bless`.
//!
//! The closest tests are `direct_sql_sees_only_allowed_rows` (`rls.rs`) and `deny_beats_allow_end_to_end` (`access.rs`). They
//! check a few chosen callers on `articles`; they cannot be extended, because a record covers every caller and every area.

#[path = "permissions_recorded/policies.rs"]
mod policies_held;

use headla_access::allowed_columns;
use headla_core::access::resources;
use headla_core::demo::ACCOUNTS;
use headla_core::{is_uuid, Caller, Snapshot, ANON_ROLE, PRIVILEGES};
use headla_db::{ddl, rls::policy_statements};
use headla_services::NewUser;
use headla_testkit::{demo_passwords, with_env, Env};
use headla_testroot::recorded;
use sqlx::AssertSqlSafe;
use std::path::PathBuf;

const PERMISSIONS: &str = "demo_permissions.golden.txt";
const POLICIES: &str = "demo_policies.golden.txt";
const PASSWORD: &str = "fixture-key-delta-6047";

fn path(file: &str) -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(file)
}

/// A caller and the name it has in the record.
type Named = (String, Caller);

/// A person without a role, signed in.
async fn person_without_role(env: &Env) -> Caller {
    let new = NewUser {
        email: "nobody@example.com".into(),
        password: PASSWORD.into(),
        first_name: "No".into(),
        last_name: "Role".into(),
        roles: vec![],
    };
    let sys = Caller::system(None);
    env.services.users.create(new, &sys).await.unwrap();
    env.caller("nobody@example.com", PASSWORD).await.unwrap()
}

/// Every kind of caller: no sign-in, no role, the member of each demo role (the administrator is one), an editor API token.
async fn callers(env: &Env) -> Vec<Named> {
    let mut all = vec![
        ("no sign-in".to_string(), Caller::anon()),
        ("no role".to_string(), person_without_role(env).await),
    ];
    for (account, password) in ACCOUNTS.iter().zip(&demo_passwords().0) {
        let who = env.caller(account.email, password).await.unwrap();
        all.push((account.role.to_string(), who));
    }
    let admin = member(&all, "administrator").clone();
    let tokens = &env.services.api_tokens;
    let made = tokens.create("record", "editor", None, &admin).await;
    let secret = made.unwrap().secret;
    let token = env.services.auth.authenticate(Some(&secret), None).await;
    all.push(("editor API token".to_string(), token.unwrap()));
    all
}

fn member<'a>(callers: &'a [Named], name: &str) -> &'a Caller {
    &callers.iter().find(|(n, _)| n == name).unwrap().1
}

/// One file of the author and one of the administrator (see the top of this file).
async fn add_files(env: &Env, callers: &[Named]) {
    for name in ["author", "administrator"] {
        sqlx::query("INSERT INTO files (filename, uploaded_by) VALUES ($1, $2)")
            .bind(format!("{name}.txt"))
            .bind(&member(callers, name).user)
            .execute(&env.db.pool)
            .await
            .unwrap();
    }
}

/// The statement that tries `privilege` on every row of `coll`, or adds one row with the values it needs. The new article is
/// one of the demo author's (author 1), because the author may add only their own. The UPDATE reads the key, so it meets the read
/// policies too, like every change of the server; the DELETE reads no column and shows the delete policies alone.
fn statement(coll: &str, privilege: &str) -> String {
    let table = ddl::ident(coll);
    let row = match coll {
        "articles" => "(status, title, author) VALUES ('draft', 'x', 1)",
        "authors" => "(name) VALUES ('x')",
        "site_settings" => "(site_name) VALUES ('x')",
        "files" => "(filename) VALUES ('x')",
        other => panic!("say here how a minimal row of the demo collection {other} is added"),
    };
    match privilege {
        "select" => format!("SELECT count(*) FROM {table}"),
        "insert" => format!("INSERT INTO {table} {row}"),
        "update" => format!("UPDATE {table} SET id = id"),
        "delete" => format!("DELETE FROM {table}"),
        other => panic!("say here how the privilege {other} is tried"),
    }
}

/// What PostgreSQL lets `caller` do by direct SQL, tried in the request's transaction and rolled back.
async fn by_sql(env: &Env, caller: &Caller, coll: &str, privilege: &str) -> String {
    let sql = AssertSqlSafe(statement(coll, privilege));
    let mut tx = env.db.request_tx(caller).await.unwrap();
    let tried = if privilege == "select" {
        let count = sqlx::query_scalar::<_, i64>(sql).fetch_one(&mut *tx);
        count.await.map(|n| n.unsigned_abs())
    } else {
        let done = sqlx::query(sql).execute(&mut *tx).await;
        done.map(|d| d.rows_affected())
    };
    tx.rollback().await.unwrap();
    match tried {
        Ok(1) if privilege == "insert" => "row passes".into(),
        Ok(n) if privilege != "insert" => format!("rows {n}"),
        // 42501 (insufficient_privilege) is the refusal of row-level security; any other error is a fault of the statement.
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("42501") => "refused".into(),
        other => panic!("{privilege} on {coll}: {other:?}"),
    }
}

/// The first record: one line for each caller, area and privilege.
async fn permissions(env: &Env, callers: &[Named]) -> String {
    let access = env.services.ctx.access().await.unwrap();
    let collections = access.collections.iter().map(|c| c.collection.as_str());
    let collections: Vec<&str> = collections.collect();
    let areas = resources::all().into_iter().map(|r| r.id);
    let areas: Vec<&str> = collections.iter().copied().chain(areas).collect();
    let mut out = String::new();
    for (name, who) in callers {
        for area in &areas {
            for privilege in PRIVILEGES {
                let server = if access.can(who, area, privilege) {
                    "yes"
                } else {
                    "no"
                };
                let columns = allowed_columns(&access, who, area, privilege)
                    .map_or("all".to_string(), |c| c.join(" "));
                out +=
                    &format!("{name} | {area} | {privilege} | server {server} | columns {columns}");
                if collections.contains(area) {
                    let database = by_sql(env, who, area, privilege).await;
                    out += &format!(" | database {database}");
                }
                out.push('\n');
            }
        }
    }
    out
}

/// `text` with every role id replaced by the key of the role, or by its name when it has no key.
fn with_role_names(snap: &Snapshot, text: &str) -> String {
    snap.roles.iter().fold(text.to_string(), |text, role| {
        text.replace(&role.id, role.key.as_deref().unwrap_or(&role.name))
    })
}

/// The second record: every policy statement of the project, in order.
async fn policies(env: &Env) -> String {
    let snap = env.db.load_snapshot().await.unwrap();
    let mut out = String::new();
    for c in &snap.collections {
        let (statements, problems) = policy_statements(&snap, &c.collection);
        assert_eq!(problems, Vec::<String>::new(), "{}", c.collection);
        for statement in statements {
            out += &with_role_names(&snap, &statement);
            out.push('\n');
        }
    }
    out
}

/// The callers of a demo project that has files, and its first record.
async fn first_record(env: &Env) -> (Vec<Named>, String) {
    let callers = callers(env).await;
    add_files(env, &callers).await;
    let now = permissions(env, &callers).await;
    (callers, now)
}

/// Give `role` the grant `effect` on `privilege` of the articles; the lines of the first record that it changes, as they are after.
async fn changed_by_grant(env: &Env, role: &str, privilege: &str, effect: &str) -> Vec<String> {
    let (callers, before) = first_record(env).await;
    let sys = Caller::system(None);
    let roles = &env.services.roles;
    let grant = roles.set_grant(role, "articles", privilege, Some(effect), None, &sys);
    grant.await.unwrap();
    let after = permissions(env, &callers).await;
    let reported = recorded::compare(&before, &after, 1);
    assert!(reported.is_err(), "the compare misses the {effect} grant");
    assert_eq!(before.lines().count(), after.lines().count());
    let pairs = before.lines().zip(after.lines());
    pairs
        .filter(|(was, is)| was != is)
        .map(|(_, is)| is.to_string())
        .collect()
}

/// Does `text` hold a UUID anywhere?
fn holds_uuid(text: &str) -> bool {
    let text = text.to_lowercase();
    text.as_bytes()
        .windows(36)
        .any(|w| std::str::from_utf8(w).is_ok_and(is_uuid))
}

#[tokio::test]
async fn the_demo_permissions_are_as_recorded() {
    with_env(true, |env| async move {
        let (_, now) = first_record(&env).await;
        recorded::assert_same(&path(PERMISSIONS), &now, 200);
    })
    .await;
}

#[tokio::test]
async fn the_demo_database_policies_are_as_recorded() {
    with_env(true, |env| async move {
        recorded::assert_same(&path(POLICIES), &policies(&env).await, 20);
    })
    .await;
}

#[tokio::test]
async fn a_new_grant_shows_in_the_record() {
    with_env(true, |env| async move {
        let changed = changed_by_grant(&env, "author", "delete", "allow").await;
        // All six articles, also the two the author can't read: a plain DELETE reads no column, so only the delete grant counts.
        let line = "author | articles | delete | server yes | columns all | database rows 6";
        assert_eq!(changed, [line]);
    })
    .await;
}

#[tokio::test]
async fn a_new_deny_shows_in_the_record() {
    with_env(true, |env| async move {
        let changed = changed_by_grant(&env, "editor", "select", "deny").await;
        // Both callers of the role see no row any more. An UPDATE that reads a column needs the read grant too; the plain DELETE
        // reads none, so its six rows stay.
        let lines = ["editor", "editor API token"].map(|who| {
            [("select", "no"), ("update", "yes")].map(|(privilege, server)| {
                format!("{who} | articles | {privilege} | server {server} | columns all | database rows 0")
            })
        });
        assert_eq!(changed, lines.concat());
    })
    .await;
}

#[test]
fn the_record_holds_no_role_id() {
    assert!(holds_uuid(&format!("('{ANON_ROLE}' = ANY")), "the search");
    for file in [PERMISSIONS, POLICIES] {
        let text = std::fs::read_to_string(path(file)).unwrap();
        let line = text.lines().find(|l| holds_uuid(l));
        assert_eq!(line, None, "{file}");
    }
}

#[tokio::test]
#[ignore = "writes the recorded files"]
async fn bless() {
    with_env(true, |env| async move {
        let (_, now) = first_record(&env).await;
        recorded::bless(&path(PERMISSIONS), &now);
        recorded::bless(&path(POLICIES), &policies(&env).await);
    })
    .await;
}
