//! What the statements that use a refresh token decide about its session (issue #1398): used, moved to another token version by a change
//! of the person's own, expired, ended or unknown, and what each leaves in the table. The closest test is
//! `only_a_live_session_one_version_behind_is_kept_by_a_raise` in `raise.rs`, which moves a session in the same way; it is at the function
//! length limit and never renews. `crates/server/tests/session_renewal.rs` renews on PostgreSQL, but the merge gate does not run the tests of
//! another crate for a mutant of this one.

mod common;
#[path = "common/schema.rs"]
mod schema;
#[path = "common/waiting.rs"]
mod waiting;

use headla_core::{ApiResult, Attachments, Audit, Caller, User};
use headla_db::{
    Attempt, Db, DeviceRepository, DeviceSeen, NewSession, PgDeviceRepository, PgSessionRepository,
    PgUserRepository, Race, Renew, Renewed, SessionRepository, UserRepository,
};

const HOUR: f64 = 3600.0;

/// A schema with one active person of token version 0; None when the tests that need a database are skipped.
async fn project(test: &str) -> Option<(Db, PgSessionRepository)> {
    let db = schema::schema(test).await?;
    let ann = User {
        id: "u1".into(),
        email: "ann@example.com".into(),
        password_hash: "x".into(),
        status: "active".into(),
        ..Default::default()
    };
    let audit = Audit::new(&Caller::system(None), "create", "users", "u1");
    let users = PgUserRepository { db: db.clone() };
    users.insert(&ann, &[], audit).await.expect("the person");
    Some((db.clone(), PgSessionRepository { db }))
}

/// A new session `id` with the refresh token `id`, of the person's version now.
async fn sign_in(db: &Db, sessions: &PgSessionRepository, id: &str) {
    let version = "SELECT token_version::int8 FROM headla_users";
    let version = sqlx::query_scalar(version).fetch_one(&db.pool).await;
    let new = NewSession {
        id,
        token_hash: id,
        user_id: "u1",
        ttl_secs: HOUR,
        absolute_secs: 24.0 * HOUR,
        absolute_until: None,
        persistent: true,
        user_agent: "test",
        ip_address: None,
        created: None,
        token_version: version.expect("the version"),
    };
    sessions.insert(new).await.expect("a session");
}

/// Renew with the token `old`, for a caller who read the token version `version`; the new token is `old` and an `n`.
async fn renew(
    sessions: &PgSessionRepository,
    old: &str,
    version: i64,
) -> ApiResult<Attempt<Renewed>> {
    let new_hash = format!("{old}n");
    let renew = Renew {
        old_hash: old,
        new_hash: &new_hash,
        ttl_secs: 2.0 * HOUR,
        idle_secs: HOUR,
        grace_secs: 60.0,
        version,
    };
    sessions.renew(renew).await
}

async fn race(sessions: &PgSessionRepository, token_hash: &str, version: i64) -> Attempt<()> {
    let race = Race {
        token_hash,
        user_agent: "test",
        idle_secs: HOUR,
        version,
    };
    sessions.take_replaced(race).await.expect("a raced use")
}

async fn run(db: &Db, sql: &'static str) {
    let done = sqlx::query(sql).execute(&db.pool).await;
    done.unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// The current token of each session.
async fn tokens(db: &Db) -> Vec<String> {
    let sql = "SELECT token_hash FROM headla_sessions ORDER BY 1";
    let all = sqlx::query_scalar(sql).fetch_all(&db.pool).await;
    all.expect("the sessions")
}

#[tokio::test]
async fn a_token_is_used_only_for_the_version_the_caller_read() {
    let Some((db, sessions)) = project("session_use").await else {
        return;
    };
    sign_in(&db, &sessions, "a").await;
    // The person's own change moved the session to version 1 after the caller had read version 0.
    run(&db, "UPDATE headla_users SET token_version = 1").await;
    run(&db, "UPDATE headla_sessions SET token_version = 1").await;
    let moved = renew(&sessions, "a", 0).await;
    let kept = tokens(&db).await;
    let done = renew(&sessions, "a", 1).await;
    let replaced = tokens(&db).await;
    let again = renew(&sessions, "a", 1).await;
    let raced = [
        race(&sessions, "a", 0).await,
        race(&sessions, "a", 1).await,
        race(&sessions, "a", 1).await,
    ];
    db.drop_schema().await;
    assert_eq!((moved, kept), (Ok(Attempt::Moved), vec!["a".to_string()]));
    let Ok(Attempt::Done(done)) = done else {
        panic!("not renewed: {done:?}")
    };
    assert!(done.persistent);
    assert!((done.secs - 2.0 * HOUR).abs() < 60.0, "{done:?}");
    assert_eq!(replaced, ["an"]);
    assert_eq!(again, Ok(Attempt::Unknown), "a replaced token");
    // A raced use that finds a moved session leaves the grace; the next one ends it.
    assert_eq!(raced, [Attempt::Moved, Attempt::Done(()), Attempt::Unknown]);
}

// The closest test is the one above, whose session lives through every use; here each use ends one.
#[tokio::test]
async fn a_token_of_a_session_that_ended_is_not_used_and_the_session_goes() {
    let Some((db, sessions)) = project("session_ended").await else {
        return;
    };
    let ends = [
        (
            "UPDATE headla_users SET token_version = token_version + 1",
            Attempt::Ended,
        ),
        (
            "UPDATE headla_users SET status = 'suspended'",
            Attempt::Ended,
        ),
        (
            "UPDATE headla_sessions SET expires = now()",
            Attempt::Expired,
        ),
        (
            "UPDATE headla_sessions SET absolute_until = now()",
            Attempt::Expired,
        ),
        (
            "UPDATE headla_sessions SET last_active = now() - interval '61 minutes'",
            Attempt::Expired,
        ),
    ];
    let back = "UPDATE headla_users SET status = 'active', token_version = 0";
    let mut found = Vec::new();
    for (end, _) in ends {
        // `r` was renewed a moment ago, so its replaced token has a grace.
        sign_in(&db, &sessions, "r").await;
        let renewed = renew(&sessions, "r", 0).await;
        assert!(matches!(renewed, Ok(Attempt::Done(_))), "{renewed:?}");
        run(&db, end).await;
        let raced = race(&sessions, "r", 0).await;
        let after_race = tokens(&db).await.len();
        run(&db, "DELETE FROM headla_sessions").await;
        run(&db, back).await;
        sign_in(&db, &sessions, "a").await;
        run(&db, end).await;
        let refused = renew(&sessions, "a", 0).await;
        found.push((raced, after_race, refused, tokens(&db).await.len()));
        run(&db, back).await;
    }
    db.drop_schema().await;
    for ((end, expected), found) in ends.into_iter().zip(found) {
        // A raced use removes a session that ended; one that expired only loses its grace. A renewal removes both.
        let left = usize::from(expected == Attempt::Expired);
        let refused = match expected {
            Attempt::Expired => Attempt::Expired,
            _ => Attempt::Ended,
        };
        assert_eq!(found, (expected, left, Ok(refused), 0), "{end}");
    }
}

// The closest test is `a_token_is_used_only_for_the_version_the_caller_read` above, where the change is saved before the renewal; here
// the renewal waits for it, so its snapshot still has the person as they were.
#[tokio::test]
async fn a_renewal_that_waits_for_the_persons_own_change_does_not_end_the_session() {
    let Some((db, sessions)) = project("session_waits").await else {
        return;
    };
    sign_in(&db, &sessions, "a").await;
    let mut change = db.begin().await.expect("a transaction");
    let raise = "UPDATE headla_users SET token_version = 1";
    let carry = "UPDATE headla_sessions SET token_version = 1";
    for sql in [raise, carry] {
        let raised = sqlx::query(sql).execute(&mut *change).await;
        raised.expect("the change");
    }
    let save = async {
        waiting::until_waiting(&mut change, 1, || false).await;
        change.commit().await.expect("the save");
    };
    let (found, ()) = tokio::join!(renew(&sessions, "a", 0), save);
    let next = renew(&sessions, "a", 1).await;
    db.drop_schema().await;
    assert_eq!(found, Ok(Attempt::Moved));
    assert!(matches!(next, Ok(Attempt::Done(_))), "{next:?}");
}

/// Closest test: `a_sign_in_from_a_second_browser_stores_the_device_and_the_notice_together` in `crates/server/tests/device_notice.rs`,
/// which signs in over HTTP and which the merge gate does not run for a change of this crate. The name of the program is stored cut (issue #1860).
#[tokio::test]
async fn a_device_is_first_new_or_known_and_its_program_name_is_stored_cut() {
    let Some((db, _)) = project("device_seen").await else {
        return;
    };
    let devices = PgDeviceRepository { db: db.clone() };
    let (long, none) = ("é".repeat(100 * 1024), Attachments::default());
    for (fingerprint, found) in [
        ("f1", DeviceSeen::First),
        ("f1", DeviceSeen::Known),
        ("f2", DeviceSeen::New),
    ] {
        let seen = devices.seen("u1", fingerprint, &long, &none);
        assert_eq!(seen.await, Ok(found), "{fingerprint}");
    }
    let lengths = "SELECT length(user_agent)::int8 FROM headla_devices";
    let lengths: Vec<i64> = sqlx::query_scalar(lengths)
        .fetch_all(&db.pool)
        .await
        .expect("the devices");
    assert_eq!(lengths, [300, 300]);
}
