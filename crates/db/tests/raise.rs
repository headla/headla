//! A raise that keeps the person's own session (`Raise::EndOthers`) says whether that session moved to the new version: yes
//! for a live session one version behind, no for one that does not exist or missed a raise. The closest test is
//! `a_sealed_column_writes_back_only_the_values_that_changed` in `sealed.rs`, the other test of this crate that writes through
//! a repository; it is about sealed columns, so it cannot be extended. The server tests of the raise live in another crate,
//! and the merge gate's mutation testing runs only the tests of the crate it mutates (here `headla-db`).
//!
//! Turning two-factor sign-in off is a raise too: the same test runs it (helpers `turn_off` and `check_turn_off`, so the test
//! stays under 50 lines), as it already holds a person, and a turn-off
//! or an administrator's reset of a person who is not there answers not-found, never forbidden (#889).
//!
//! It also asks who holds a refresh token (`holder`, #1173), as it already stores a session with a known one, and what the refusal of a
//! foreign key says (#1445) and that of a table whose name is taken (#1583), as it already has a database.

mod common;

use common::config;
use headla_core::{ApiError, ApiResult, Audit, Caller, FieldError, User};
use headla_db::{
    db_err, Checked, Db, Holder, NewSession, PersonChange, PgSessionRepository,
    PgTwoFactorRepository, PgUserRepository, Raise, SessionRepository, TwoFactorRepository,
    UserRepository,
};

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "users", "u1")
}

fn session<'a>(id: &'a str, hash: &'a str, version: i64) -> NewSession<'a> {
    NewSession {
        id,
        token_hash: hash,
        user_id: "u1",
        ttl_secs: 3600.0,
        absolute_secs: 86400.0,
        absolute_until: None,
        persistent: false,
        user_agent: "test",
        ip_address: None,
        created: None,
        token_version: version,
    }
}

/// Raise the person with `raise`; the new version and whether the session was kept.
async fn save(users: &PgUserRepository, u: &User, raise: Raise<'_>) -> (i64, bool) {
    let nothing = PersonChange::of(&u.id);
    let saved = users
        .update(&nothing, None, raise, audit("user_updated"))
        .await;
    let saved = saved.expect("the save");
    (saved.version, saved.kept)
}

#[tokio::test]
async fn only_a_live_session_one_version_behind_is_kept_by_a_raise() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_raise_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let users = PgUserRepository { db: db.clone() };
    let sessions = PgSessionRepository { db: db.clone() };
    let u = User {
        id: "u1".into(),
        email: "ann@example.com".into(),
        password_hash: "x".into(),
        status: "active".into(),
        ..Default::default()
    };
    users
        .insert(&u, &[], audit("user_created"))
        .await
        .expect("the person");
    let start = save(&users, &u, Raise::No).await.0;
    sessions
        .insert(session("s1", "h1", start))
        .await
        .expect("s1");
    let holders = [sessions.holder("h1").await, sessions.holder("h9").await];
    sessions
        .insert(session("s2", "h2", start))
        .await
        .expect("s2");
    let live = save(&users, &u, Raise::EndOthers("s1")).await;
    let missing = save(&users, &u, Raise::EndOthers("nobody")).await;
    // s2 stayed at `start` while two raises went by: it is not carried.
    let behind = save(&users, &u, Raise::EndOthers("s2")).await;
    let turned_off = turn_off(&db).await;
    let broken = broken_links(&db).await;
    let taken = sqlx::query("CREATE TABLE headla_users (id int)");
    let taken = taken.execute(&db.pool).await.map_err(|e| db_err(e, true));
    db.drop_schema().await;
    let ann = Holder {
        user: "u1".into(),
        session: "s1".into(),
    };
    assert_eq!(holders, [Ok(Some(ann)), Ok(None)]);
    assert_eq!(
        live,
        (start + 1, true),
        "the live session moves to the new version"
    );
    assert_eq!(missing, (start + 2, false), "no such session");
    assert_eq!(behind, (start + 3, false), "a session that missed a raise");
    check_turn_off(turned_off, start + 4);
    check_broken_links(broken);
    let said = "A table with that name already exists.";
    assert_eq!(taken.err(), Some(ApiError::not_unique(said)));
}

/// What is said when PostgreSQL refuses a foreign key, with its detail and without.
async fn broken_links(db: &Db) -> [ApiError; 2] {
    let detailed =
        "DO $$ BEGIN RAISE foreign_key_violation USING MESSAGE = 'violates foreign key constraint',
        DETAIL = 'Key (author)=(7) is not present in table \"authors\".'; END $$";
    let bare = "DO $$ BEGIN RAISE foreign_key_violation USING MESSAGE = 'violates foreign key constraint'; END $$";
    let detailed = sqlx::query(detailed).execute(&db.pool).await.unwrap_err();
    let bare = sqlx::query(bare).execute(&db.pool).await.unwrap_err();
    [detailed, bare].map(|refused| db_err(refused, true))
}

/// Both are an unknown reference, at the field when the detail names it, and neither says the text of the database.
fn check_broken_links(broken: [ApiError; 2]) {
    let said = "There is no item 7 in \"authors\" to link.";
    let at_the_field = ApiError::UnknownReference(FieldError::new("author", said));
    let unknown = "A link points to an item that does not exist.".to_string();
    assert_eq!(broken, [at_the_field, ApiError::InvalidForeignKey(unknown)]);
}

/// Turn two-factor off for `u1`, then turn it off and reset it for a person who is not there.
async fn turn_off(db: &Db) -> (ApiResult<i64>, ApiResult<i64>, ApiResult<()>) {
    let factor = PgTwoFactorRepository { db: db.clone() };
    let off = factor.disable("u1").await;
    (
        off,
        factor.disable("nobody").await,
        factor.reset("nobody", &Checked::AnyRoles).await,
    )
}

/// The turn-off raised the version to `version`; the missing person answers not-found to both calls.
fn check_turn_off(turned_off: (ApiResult<i64>, ApiResult<i64>, ApiResult<()>), version: i64) {
    let (off, gone_off, gone_reset) = turned_off;
    assert_eq!(
        off,
        Ok(version),
        "turning two-factor off raises the version"
    );
    assert!(
        matches!(gone_off, Err(ApiError::NotFound(_))),
        "{gone_off:?}"
    );
    assert!(
        matches!(gone_reset, Err(ApiError::NotFound(_))),
        "{gone_reset:?}"
    );
}
