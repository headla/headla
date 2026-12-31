//! A change of a person's account is saved only while the person holds the roles it was checked against (issue #1122): each write a
//! user manager may make is run while the person becomes an administrator, against PostgreSQL.
//!
//! The closest test is `two_role_changes_at_once_do_not_bring_a_role_back` in `access.rs`, which overlaps two changes of one person's
//! roles. It holds the person's row and then the revision row, which ending a session never writes, and both of its changes go through
//! the services; here the promotion is the open transaction that the write waits for, so every write can be run the same way.

use headla_core::demo::ADMINISTRATOR_ROLE_ID;
use headla_core::{roles_changed_meanwhile, ApiError, ApiResult, Caller};
use headla_services::auth::Proof;
use headla_services::{NewUser, UserPatch};
use headla_testkit::wait::{wait_for_lock_waiters, WORKER};
use headla_testkit::{with_env, Env, ADMIN_PW};

/// Every write of `check_account`, by the name [`write`] knows it by.
const WRITES: [&str; 9] = [
    "password",
    "email",
    "status",
    "removal",
    "second factor",
    "one session",
    "all sessions",
    "lock",
    "invite",
];

const PASSWORD: &str = "a long passphrase 8841";

fn proof() -> Proof<'static> {
    Proof {
        password: PASSWORD,
        code: "",
    }
}

/// Make a person with the roles `roles`; their id.
async fn person(env: &Env, name: &str, roles: Vec<String>) -> String {
    let new = NewUser {
        email: format!("{name}@example.com"),
        password: PASSWORD.into(),
        first_name: String::new(),
        last_name: String::new(),
        roles,
    };
    let made = env.services.users.create(new, &Caller::system(None)).await;
    made.expect("the person")
}

/// Someone who may change and remove people and is no administrator.
async fn manager(env: &Env) -> Caller {
    let (roles, sys) = (&env.services.roles, Caller::system(None));
    let role = roles.create("People", "", &sys).await.expect("the role");
    for right in ["update", "delete"] {
        let grant = roles.set_grant(&role, "headla:users", right, Some("allow"), None, &sys);
        grant.await.expect("the grant");
    }
    person(env, "manager", vec![role]).await;
    let signed_in = env.caller("manager@example.com", PASSWORD).await;
    signed_in.expect("the manager signs in")
}

/// A person with something for each write to change: a session, a locked account and a second factor; invited for the invite. Their id
/// and their session.
async fn target(env: &Env, name: &str, write: &str) -> (String, String) {
    let id = person(env, name, vec![]).await;
    let caller = env.caller(&format!("{name}@example.com"), PASSWORD).await;
    let session = caller.expect("a session").session.expect("its id");
    let set = "UPDATE headla_users SET totp_enabled = true, locked_until = now() + interval '1 hour', status = $2 WHERE id = $1";
    let status = if write == "invite" {
        "invited"
    } else {
        "active"
    };
    let set = sqlx::query(set).bind(&id).bind(status);
    set.execute(&env.db.pool).await.expect("the account");
    (id, session)
}

/// Make the change `write` of the person `id` as `who`.
async fn write(env: &Env, write: &str, (id, session): (&str, &str), who: &Caller) -> ApiResult<()> {
    let s = &env.services;
    let mut patch = UserPatch::default();
    match write {
        "password" => patch.password = Some("another long passphrase 7702".into()),
        "email" => patch.email = Some(format!("new-{id}@example.com")),
        "status" => patch.status = Some("suspended".into()),
        "name" => patch.first_name = Some("Anna".into()),
        "removal" => return s.users.delete(id, who).await,
        "second factor" => return s.two_factor.reset(id, (who, proof())).await,
        "one session" => return s.sessions.end(id, session, (who, proof())).await,
        "all sessions" => return s.sessions.end_all(id, (who, proof())).await.map(|_| ()),
        "lock" => return s.users.unlock(id, who).await,
        "invite" => return s.users.resend_invite(id, who).await,
        other => panic!("no such write: {other}"),
    }
    s.users.update(id, &patch, who).await.map(|_| ())
}

/// Run `change` while the person `id` becomes an administrator.
async fn while_promoted(
    env: &Env,
    id: &str,
    change: impl std::future::Future<Output = ApiResult<()>>,
) -> ApiResult<()> {
    let promote = "INSERT INTO headla_user_roles (user_id, role_id) VALUES ($1, $2)";
    while_changed(env, id, promote, change).await
}

/// Run `change` while another request changes the person `id`: `other` (the person is `$1`, the Administrator role `$2`) is written
/// but not committed until the change, which read the person before it, waits for the person's row.
async fn while_changed(
    env: &Env,
    id: &str,
    other: &'static str,
    change: impl std::future::Future<Output = ApiResult<()>>,
) -> ApiResult<()> {
    let mut held = env.db.pool.begin().await.expect("a transaction");
    for sql in [
        "SELECT id FROM headla_users WHERE id = $1 AND $2 <> '' FOR UPDATE",
        other,
    ] {
        let run = sqlx::query(sql).bind(id).bind(ADMINISTRATOR_ROLE_ID);
        run.execute(&mut *held).await.expect("the other change");
    }
    let commit = async {
        wait_for_lock_waiters(&mut held, 1, WORKER).await;
        held.commit().await.expect("the other change is saved");
    };
    tokio::join!(change, commit).0
}

/// All that a write could change: the account, the sessions, the activity list, the links and the messages.
async fn stored(env: &Env, id: &str) -> String {
    sqlx::query_scalar(
        "SELECT concat_ws(' | ', (SELECT to_jsonb(u) FROM headla_users u WHERE id = $1),
            (SELECT count(*) FROM headla_sessions WHERE user_id = $1),
            (SELECT count(*) FROM headla_one_time_tokens WHERE user_id = $1),
            (SELECT count(*) FROM headla_activity WHERE item = $1), (SELECT count(*) FROM headla_outbox))",
    )
    .bind(id)
    .fetch_one(&env.db.pool)
    .await
    .expect("the stored account")
}

/// Every write by a manager, each to a person of its own, who becomes an administrator meanwhile when `promoted`: its name, its answer
/// and whether anything stored changed.
async fn all_writes(env: &Env, promoted: bool) -> Vec<(&'static str, ApiResult<()>, bool)> {
    let manager = manager(env).await;
    let mut done = vec![];
    for (i, name) in WRITES.into_iter().enumerate() {
        let (id, session) = target(env, &format!("person-{i}"), name).await;
        let before = stored(env, &id).await;
        let change = write(env, name, (&id, &session), &manager);
        let answer = if promoted {
            while_promoted(env, &id, change).await
        } else {
            change.await
        };
        done.push((name, answer, stored(env, &id).await != before));
    }
    done
}

#[tokio::test]
async fn a_change_is_refused_when_the_person_becomes_an_administrator_after_the_check() {
    with_env(true, |env| async move {
        let refused = WRITES.map(|name| (name, Err(roles_changed_meanwhile()), false));
        assert_eq!(all_writes(&env, true).await, refused);
    })
    .await;
}

#[tokio::test]
async fn a_change_is_saved_when_the_roles_stay_as_they_were() {
    with_env(true, |env| async move {
        let saved = WRITES.map(|name| (name, Ok(()), true));
        assert_eq!(all_writes(&env, false).await, saved);
    })
    .await;
}

/// An administrator may change an administrator, and everyone their own account, so neither is held to the roles.
#[tokio::test]
async fn an_administrator_and_the_person_themselves_are_not_held_to_the_roles() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await;
        let admin = admin.expect("the administrator");
        for (i, name) in ["email", "lock"].into_iter().enumerate() {
            let (id, session) = target(&env, &format!("person-{i}"), name).await;
            let saved = while_promoted(&env, &id, write(&env, name, (&id, &session), &admin)).await;
            assert_eq!(saved, Ok(()), "{name}");
        }
        let own = manager(&env).await;
        let id = own.user.clone().unwrap_or_default();
        let saved = while_promoted(&env, &id, write(&env, "status", (&id, ""), &own)).await;
        assert_eq!(saved, Ok(()), "their own account");
    })
    .await;
}

/// Issue #1163. The closest test is `two_saves_of_a_person_at_once_keep_the_values_of_both` in `person_saves.rs`: its changes are made by
/// the system, for a person whose roles stay; here a user manager renames someone who becomes an administrator meanwhile.
#[tokio::test]
async fn a_change_of_a_name_keeps_the_account_that_was_changed_meanwhile() {
    with_env(true, |env| async move {
        let manager = manager(&env).await;
        let (id, session) = target(&env, "person", "name").await;
        // The person becomes an administrator and gets another address, password and status.
        let other = "WITH promoted AS (INSERT INTO headla_user_roles (user_id, role_id) VALUES ($1, $2))
            UPDATE headla_users SET email = 'new@example.com', email_verified = true, password_hash = 'new', status = 'suspended',
                last_name = 'Lee' WHERE id = $1";
        let change = write(&env, "name", (&id, &session), &manager);
        let saved = while_changed(&env, &id, other, change).await;
        assert_eq!(saved, Ok(()));
        let now = env.repos.users.get(&id).await.expect("a read");
        let now = now.expect("the person");
        assert_eq!((now.first_name.as_str(), now.last_name.as_str()), ("Anna", "Lee"));
        let account = (now.email.as_str(), now.password_hash.as_str(), now.status.as_str());
        assert_eq!(account, ("new@example.com", "new", "suspended"));
        assert!(now.email_verified, "the new address stays verified");
        assert!(now.locked_until > 0, "a new name lifts no lock");
    })
    .await;
}

/// The links, the messages and the activity entries about the person `id`: what an invite sent again adds to.
async fn sent(env: &Env, id: &str) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM headla_one_time_tokens WHERE user_id = $1), (SELECT count(*) FROM headla_outbox),
            (SELECT count(*) FROM headla_activity WHERE item = $1)",
    )
    .bind(id)
    .fetch_one(&env.db.pool)
    .await
    .expect("what was sent")
}

/// Issue #1409. The closest test is `a_change_is_refused_when_the_person_becomes_an_administrator_after_the_check`: there the roles change
/// meanwhile and only a user manager is refused; here the status changes, and an administrator is refused too.
#[tokio::test]
async fn an_invite_is_not_sent_again_while_the_person_accepts_the_first_one() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await;
        let admin = admin.expect("the administrator");
        let manager = manager(&env).await;
        let accept = "UPDATE headla_users SET status = 'active', password_hash = 'chosen' WHERE id = $1 AND $2 <> ''";
        let refusal = "This person has already accepted their invite.";
        for (name, who) in [("for-admin", &admin), ("for-manager", &manager)] {
            let (id, session) = target(&env, name, "invite").await;
            let before = sent(&env, &id).await;
            let again = write(&env, "invite", (&id, &session), who);
            let answer = while_changed(&env, &id, accept, again).await;
            assert_eq!(answer, Err(ApiError::conflict(refusal)), "{name}");
            assert_eq!(sent(&env, &id).await, before, "{name}: nothing is stored");
        }
    })
    .await;
}
