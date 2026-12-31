//! A change of a person's roles is saved only against the roles it was checked against (issue #1106). The closest test is
//! `only_a_live_session_one_version_behind_is_kept_by_a_raise` in `raise.rs`, which saves a person through the same repository; it is
//! about sessions, makes no role and is near 50 lines, so it cannot be extended. The two requests at once are
//! `two_role_changes_at_once_do_not_bring_a_role_back` in `crates/services/tests/access.rs`, another crate, whose tests the merge
//! gate does not run for a mutant of this one.

mod common;
#[path = "common/schema.rs"]
mod schema;

use headla_core::{roles_changed_meanwhile, ApiResult, Audit, Caller, User};
use headla_db::{
    Checked, Db, NewSession, PersonChange, PgSessionRepository, PgTwoFactorRepository,
    PgUserRepository, Raise, RoleChange, SessionRepository, TwoFactorRepository, UserRepository,
};

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "users", "u1")
}

fn list(roles: &[&str]) -> Vec<String> {
    roles.iter().map(|r| r.to_string()).collect()
}

/// The person as the test saves them, with the first name `name`.
fn person(name: &str) -> User {
    User {
        id: "u1".into(),
        email: "ann@example.com".into(),
        first_name: name.into(),
        password_hash: "x".into(),
        status: "active".into(),
        ..Default::default()
    }
}

/// The change of the person's first name to `name`.
fn named(name: &str) -> PersonChange<'_> {
    PersonChange {
        first_name: Some(name),
        ..PersonChange::of("u1")
    }
}

/// Save the person as `name` with the roles `new`, checked against `checked`: the answer, and the name and roles stored after it.
async fn save(
    users: &PgUserRepository,
    name: &str,
    checked: &[&str],
    new: &[&str],
) -> (ApiResult<()>, String, Vec<String>) {
    let (checked, new) = (list(checked), list(new));
    let change = RoleChange {
        checked: &checked,
        new: Some(&new),
    };
    let answer = users
        .update(&named(name), Some(change), Raise::EndAll, audit("update"))
        .await
        .map(|_| ());
    let stored = users.get("u1").await.expect("a read").expect("the person");
    let roles = users.roles("u1").await.expect("the roles");
    (answer, stored.first_name, roles)
}

/// A schema of its own named after `test`, with the roles `r1` and `r2` and the person, who holds `r1`; None when the tests that need
/// a database are skipped.
async fn project(test: &str) -> Option<(Db, PgUserRepository)> {
    let db = schema::schema(test).await?;
    sqlx::query("INSERT INTO headla_roles (id, name) VALUES ('r1', 'One'), ('r2', 'Two')")
        .execute(&db.pool)
        .await
        .expect("two roles");
    let users = PgUserRepository { db: db.clone() };
    users
        .insert(&person("Ann"), &list(&["r1"]), audit("create"))
        .await
        .expect("the person");
    Some((db, users))
}

#[tokio::test]
async fn roles_are_saved_only_against_the_roles_they_were_checked_against() {
    let Some((db, users)) = project("role_change").await else {
        return;
    };
    let current = save(&users, "Bea", &["r1"], &["r1", "r2"]).await;
    // Checked against the roles from before that change: nothing of the save is kept.
    let stale = save(&users, "Cleo", &["r1"], &["r1"]).await;
    let again = save(&users, "Dora", &["r1", "r2"], &[]).await;
    db.drop_schema().await;
    assert_eq!(current, (Ok(()), "Bea".into(), list(&["r1", "r2"])));
    let refused = Err(roles_changed_meanwhile());
    assert_eq!(stale, (refused, "Bea".into(), list(&["r1", "r2"])));
    assert_eq!(again, (Ok(()), "Dora".into(), vec![]));
}

/// Store the sessions `s1` and `s2` of the person.
async fn two_sessions(sessions: &PgSessionRepository) {
    for (id, token_hash) in [("s1", "h1"), ("s2", "h2")] {
        let new = NewSession {
            id,
            token_hash,
            user_id: "u1",
            ttl_secs: 3600.0,
            absolute_secs: 86400.0,
            absolute_until: None,
            persistent: false,
            user_agent: "test",
            ip_address: None,
            created: None,
            token_version: 0,
        };
        sessions.insert(new).await.expect("a session");
    }
}

/// The answer of every write to the account of the person that takes the roles it was checked against, the removal last; an ended
/// session and ended sessions answer how many.
async fn writes(db: &Db, checked: &Checked) -> Vec<(&'static str, ApiResult<u64>)> {
    let users = PgUserRepository { db: db.clone() };
    let factor = PgTwoFactorRepository { db: db.clone() };
    let sessions = PgSessionRepository { db: db.clone() };
    let save = match checked {
        Checked::Roles(checked) => Some(RoleChange { checked, new: None }),
        Checked::AnyRoles => None,
    };
    let bea = named("Bea");
    let saved = users.update(&bea, save, Raise::No, audit("update"));
    let one = sessions.delete_one("u1", "s1", checked);
    let none = sessions.delete_one("u1", "nobody", checked);
    vec![
        ("save", saved.await.map(|_| 0)),
        ("one session", one.await.map(u64::from)),
        ("no such session", none.await.map(u64::from)),
        ("sessions", sessions.delete_for_user("u1", checked).await),
        (
            "second factor",
            factor.reset("u1", checked).await.map(|_| 0),
        ),
        (
            "lock",
            users
                .unlock("u1", checked, Some(audit("lift")))
                .await
                .map(|_| 0),
        ),
        (
            "entry",
            users
                .send_invite_again("u1", checked, audit("invite"))
                .await
                .map(|_| 0),
        ),
        (
            "removal",
            users
                .delete("u1", checked, audit("delete"))
                .await
                .map(|_| 0),
        ),
    ]
}

/// The person, their sessions, their roles and the activity list, as the writes find and leave them.
async fn stored(db: &Db) -> (Option<String>, i64, i64, Vec<String>) {
    sqlx::query_as(
        "SELECT (SELECT to_jsonb(u)::text FROM headla_users u), (SELECT count(*) FROM headla_sessions),
            (SELECT count(*) FROM headla_user_roles),
            (SELECT array_agg(action ORDER BY id) FROM headla_activity)",
    )
    .fetch_one(&db.pool)
    .await
    .expect("what is stored")
}

/// Issue #1122. The closest test is the one above, which saves a list of roles; these writes leave the roles alone, and it is about
/// the roles and the name that are stored after each save.
#[tokio::test]
async fn an_account_is_changed_only_against_the_roles_it_was_checked_against() {
    let Some((db, _)) = project("account_change").await else {
        return;
    };
    two_sessions(&PgSessionRepository { db: db.clone() }).await;
    let before = stored(&db).await;
    let stale = writes(&db, &Checked::Roles(list(&["r1", "r2"]))).await;
    let after = stored(&db).await;
    // An invite is sent again only to someone who is invited (issue #1409).
    let invited = sqlx::query("UPDATE headla_users SET status = 'invited'");
    invited.execute(&db.pool).await.expect("an invited person");
    let current = writes(&db, &Checked::Roles(list(&["r1"]))).await;
    let left = stored(&db).await;
    db.drop_schema().await;
    for (write, answer) in stale {
        assert_eq!(answer, Err(roles_changed_meanwhile()), "{write}");
    }
    assert_eq!(after, before, "a refused write changes nothing");
    let ended = |write| match write {
        "one session" | "sessions" => 1,
        _ => 0,
    };
    for (write, answer) in current {
        assert_eq!(answer, Ok(ended(write)), "{write}");
    }
    let actions = ["create", "update", "lift", "invite", "delete"];
    assert_eq!(left, (None, 0, 0, list(&actions)));
}

/// The person as saved and read back: address, first name, last name, password hash, status, whether the address is verified, the failed
/// sign-ins and whether the account is locked.
type Fields = (String, String, String, String, String, bool, i64, bool);

fn fields(u: User) -> Fields {
    (
        u.email,
        u.first_name,
        u.last_name,
        u.password_hash,
        u.status,
        u.email_verified,
        u.failed_sign_ins,
        u.locked_until > 0,
    )
}

/// A save of the person, and what it does to their fields.
type Save = (PersonChange<'static>, fn(&mut Fields));

/// Every save of the test below, in order, each on what the one before it left.
fn saves() -> Vec<Save> {
    let u1 = || PersonChange::of("u1");
    macro_rules! set {
        ($($field:ident: $value:expr),*) => { PersonChange { $($field: $value,)* ..u1() } };
    }
    vec![
        (u1(), |_| ()),
        (set!(first_name: Some("Bea")), |f| f.1 = "Bea".into()),
        (set!(last_name: Some("Lee")), |f| f.2 = "Lee".into()),
        (set!(accepts_invite: true), |f| f.4 = "active".into()),
        (set!(status: Some("suspended")), |f| {
            f.4 = "suspended".into()
        }),
        // Someone suspended meanwhile stays suspended when they use their invite.
        (set!(accepts_invite: true), |_| ()),
        // The proof of an address that is not the stored one proves nothing.
        (set!(proven_address: Some("old@example.com")), |_| ()),
        (set!(proven_address: Some("ann@example.com")), |f| {
            f.5 = true
        }),
        (set!(proven_address: Some("old@example.com")), |_| ()),
        (set!(email: Some("ann@example.com")), |_| ()),
        (set!(email: Some("bea@example.com")), |f| {
            f.0 = "bea@example.com".into();
            f.5 = false;
        }),
        (
            set!(email: Some("cleo@example.com"), proven_address: Some("cleo@example.com")),
            |f| {
                f.0 = "cleo@example.com".into();
                f.5 = true;
            },
        ),
        // The same password is no new one, so the lock stays; a new one lifts it.
        (set!(password_hash: Some("x")), |_| ()),
        (set!(password_hash: Some("y")), |f| {
            f.3 = "y".into();
            f.6 = 0;
            f.7 = false;
        }),
    ]
}

/// Issue #1156. The closest test is `roles_are_saved_only_against_the_roles_they_were_checked_against` above, which reads only the name
/// and the roles after a save; this one reads every field after a save of each field alone.
#[tokio::test]
async fn a_save_writes_only_the_fields_it_names() {
    let Some((db, users)) = project("person_change").await else {
        return;
    };
    let start = "UPDATE headla_users SET status = 'invited', failed_sign_ins = 3, locked_until = now() + interval '1 hour'";
    let start = sqlx::query(start).execute(&db.pool).await;
    start.expect("an invited, locked person");
    let read = || async { fields(users.get("u1").await.expect("a read").expect("Ann")) };
    let mut expected = vec![read().await];
    let mut found = vec![read().await];
    for (change, set) in saves() {
        let saved = users.update(&change, None, Raise::No, audit("update"));
        saved.await.expect("the save");
        let mut next = expected[expected.len() - 1].clone();
        set(&mut next);
        expected.push(next);
        found.push(read().await);
    }
    db.drop_schema().await;
    assert_eq!(found, expected);
}
