//! The renewal statement on PostgreSQL never brings an ended session back (review of #418), and deleting a role ends
//! the sessions of its members in the same transaction (#575), a member who joins during the delete too (#747). The closest test is
//! `an_idle_session_ends_on_the_server_for_both_its_tokens` in session_timeouts.rs, which sets up the same idle session; that file
//! is at the 300-line limit, so this check lives here.

mod common;

use common::{code, me, refresh, send, sign_in, token, Services};
use headla_db::{Attempt, Race, Renew};
use headla_services::RoleService;
use headla_testkit::wait::{wait_for_lock_waiters, LOCKS};
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

const DAY: f64 = 24.0 * 3600.0;

#[tokio::test]
async fn renewing_an_idle_session_removes_it_and_its_replaced_token_gives_nothing() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let pool = &env.db.pool;
        let idle = "UPDATE headla_sessions SET last_active = now() - interval '25 hours'";
        sqlx::query(idle).execute(pool).await.unwrap();
        let sql = "SELECT token_hash FROM headla_sessions WHERE user_agent = 'curl/8'";
        let old: String = sqlx::query_scalar(sql).fetch_one(pool).await.unwrap();
        let renew = Renew {
            old_hash: &old,
            new_hash: "renewed-418",
            ttl_secs: DAY,
            idle_secs: DAY,
            grace_secs: 20.0,
            version: version(pool, &user_id(pool, "editor@example.com").await).await,
        };
        // The service removes a refused session afterwards; when that fails, nothing must be left to bring back.
        let renewed = env.repos.sessions.renew(renew).await.unwrap();
        assert_eq!(renewed, Attempt::Expired);
        let sql = "SELECT count(*) FROM headla_sessions WHERE user_agent = 'curl/8'";
        let left: i64 = sqlx::query_scalar(sql).fetch_one(pool).await.unwrap();
        assert_eq!(
            left, 0,
            "the ended session is removed in the same statement"
        );
        let race = Race {
            token_hash: &old,
            user_agent: "curl/8",
            idle_secs: DAY,
            version: renew.version,
        };
        let raced = env.repos.sessions.take_replaced(race).await.unwrap();
        assert_eq!(raced, Attempt::Unknown, "the replaced token gives nothing");
    })
    .await;
}

// Issue #573. The closest test is `renewing_an_idle_session_removes_it_and_its_replaced_token_gives_nothing` above; it drives the
// session repository directly on an idle session, while this one raises the person's version and renews through the API.
#[tokio::test]
async fn raising_the_token_version_in_the_database_ends_the_session_at_its_next_renewal() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let old = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let pool = &env.db.pool;
        let raise = "UPDATE headla_users SET token_version = token_version + 1 WHERE email = 'editor@example.com'";
        sqlx::query(raise).execute(pool).await.unwrap();
        let refused = refresh(&s, &old.refresh).await;
        assert_eq!((refused.status, code(&refused)), (401, json!("INVALID_TOKEN")));
        let sql = "SELECT count(*) FROM headla_sessions WHERE user_agent = 'curl/8'";
        let left: i64 = sqlx::query_scalar(sql).fetch_one(pool).await.unwrap();
        assert_eq!(left, 0, "the session of the old version is removed");
        let new = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let renewed = refresh(&s, &new.refresh).await;
        assert_eq!(renewed.status, 200, "a session of the current version renews: {}", renewed.body);
    })
    .await;
}

// Issue #575. The closest tests are `raising_the_token_version_in_the_database_ends_the_session_at_its_next_renewal` above,
// which raises the version by hand, and `superuser_is_not_a_setting_of_a_role` in administrators.rs, which deletes roles
// through the router (that file is at the 300-line limit). These delete a role and check the sessions of its members.

/// The id of the person `email`.
async fn user_id(pool: &sqlx::PgPool, email: &str) -> String {
    let sql = "SELECT id FROM headla_users WHERE email = $1";
    sqlx::query_scalar(sql)
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The token version of the person `id`.
async fn version(pool: &sqlx::PgPool, id: &str) -> i64 {
    let sql = "SELECT token_version::int8 FROM headla_users WHERE id = $1";
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A new role with one `effect` grant, given through the API to the person `id` beside their role `keeps`; returns its id.
async fn role_held_by(
    s: &Services,
    admin: &str,
    effect: &str,
    (id, keeps): (&str, &str),
) -> String {
    let r = send(
        s,
        "POST",
        "/roles",
        Some(admin),
        json!({"name": format!("Staff {effect} {keeps}")}),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let role = r.body["data"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let grant = json!({"role": role, "collection": "headla:users", "privilege": "delete", "effect": effect});
    let r = send(s, "POST", "/permissions", Some(admin), grant).await;
    assert!(r.status < 300, "{effect}: {}", r.body);
    let roles = json!({"roles": [keeps, role]});
    let r = send(s, "PATCH", &format!("/users/{id}"), Some(admin), roles).await;
    assert_eq!(r.status, 200, "{}", r.body);
    role
}

/// The administrator's token, the editor's id and a new role the editor holds beside "editor".
async fn editor_role(s: &Services, pool: &sqlx::PgPool) -> (String, String, String) {
    let admin = token(s, "admin@example.com", ADMIN_PW).await;
    let editor = user_id(pool, "editor@example.com").await;
    let role = role_held_by(s, &admin, "allow", (&editor, "editor")).await;
    (admin, editor, role)
}

#[tokio::test]
async fn deleting_a_role_ends_the_sessions_of_its_members_and_of_nobody_else() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = token(&s, "admin@example.com", ADMIN_PW).await;
        let editor = user_id(&env.db.pool, "editor@example.com").await;
        // A deny role is a change of privilege too: deleting it gives rights.
        for effect in ["allow", "deny"] {
            let role = role_held_by(&s, &admin, effect, (&editor, "editor")).await;
            let member = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
            let other = sign_in(&s, "author@example.com", AUTHOR_PW, "curl/8").await;
            let r = send(
                &s,
                "DELETE",
                &format!("/roles/{role}"),
                Some(&admin),
                Value::Null,
            )
            .await;
            assert_eq!(r.status, 204, "{effect}: {}", r.body);
            let refused = refresh(&s, &member.refresh).await;
            assert_eq!(
                (refused.status, code(&refused)),
                (401, json!("INVALID_TOKEN")),
                "{effect}"
            );
            assert_eq!(
                me(&s, &member.access).await.status,
                401,
                "{effect}: the old access token is refused"
            );
            let kept = refresh(&s, &other.refresh).await;
            assert_eq!(
                kept.status, 200,
                "{effect}: a person without the role stays signed in: {}",
                kept.body
            );
        }
    })
    .await;
}

#[tokio::test]
async fn a_member_added_through_the_service_loses_their_sessions_even_when_the_rebuild_after_the_delete_fails(
) {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let pool = &env.db.pool;
        let (admin, editor, role) = editor_role(&s, pool).await;
        let member = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let before = version(pool, &editor).await;
        let schema = Arc::new(common::broken_schema::BrokenSchema);
        let roles = env.repos.roles.clone();
        let broken = RoleService::new(s.ctx.clone(), roles, schema, env.repos.users.clone());
        let acc = s.auth.authenticate(Some(&admin), None).await.unwrap();
        // The delete is saved and the failed rebuild is reported beside it (#748).
        let deleted = broken.delete(&role, &acc).await;
        assert!(
            deleted.is_ok_and(|d| d.rebuilt.is_err()),
            "the rebuild after the delete fails"
        );
        assert_eq!(
            version(pool, &editor).await,
            before + 1,
            "the member's version is raised"
        );
        let refused = refresh(&s, &member.refresh).await;
        assert_eq!(
            (refused.status, code(&refused)),
            (401, json!("INVALID_TOKEN"))
        );
    })
    .await;
}

#[tokio::test]
async fn an_administrator_who_deletes_a_role_they_hold_gets_fresh_tokens_and_their_other_sessions_end(
) {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = token(&s, "admin@example.com", ADMIN_PW).await;
        let me_id = user_id(&env.db.pool, "admin@example.com").await;
        let role = role_held_by(&s, &admin, "allow", (&me_id, "administrator")).await;
        let this = sign_in(&s, "admin@example.com", ADMIN_PW, "curl/8").await;
        let other = sign_in(&s, "admin@example.com", ADMIN_PW, "curl/9").await;
        let r = send(
            &s,
            "DELETE",
            &format!("/roles/{role}"),
            Some(&this.access),
            Value::Null,
        )
        .await;
        assert_eq!(r.status, 200, "{}", r.body);
        let text = |k: &str| r.body["data"][k].as_str().unwrap_or_default().to_string();
        let (access, renew) = (text("access_token"), text("refresh_token"));
        assert!(
            !access.is_empty() && !renew.is_empty(),
            "fresh tokens in the answer: {}",
            r.body
        );
        assert_eq!(
            me(&s, &access).await.status,
            200,
            "the new access token works"
        );
        assert_eq!(
            refresh(&s, &renew).await.status,
            200,
            "the new refresh token renews"
        );
        assert_eq!(
            refresh(&s, &this.refresh).await.status,
            401,
            "the old refresh token does not"
        );
        assert_eq!(
            refresh(&s, &other.refresh).await.status,
            401,
            "the other session ends"
        );
    })
    .await;
}

// Issue #747. The closest test is `deleting_a_role_ends_the_sessions_of_its_members_and_of_nobody_else` above; there every
// member is in place before the delete starts, while here another connection adds a member during the delete, so the two
// transactions must overlap and that test's single request cannot show it.
#[tokio::test]
async fn a_member_added_while_the_role_is_deleted_gets_a_raised_version() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let pool = &env.db.pool;
        let (admin, _, role) = editor_role(&s, pool).await;
        let author = user_id(pool, "author@example.com").await;
        let before = version(pool, &author).await;
        let mut joining = pool.begin().await.unwrap();
        let join = "INSERT INTO headla_user_roles (user_id, role_id) VALUES ($1, $2)";
        let insert = sqlx::query(join).bind(&author).bind(&role);
        insert.execute(&mut *joining).await.unwrap();
        let path = format!("/roles/{role}");
        let delete = send(&s, "DELETE", &path, Some(&admin), Value::Null);
        let commit = async {
            wait_for_lock_waiters(&mut joining, 1, LOCKS).await;
            joining.commit().await.unwrap();
        };
        let (deleted, ()) = tokio::join!(delete, commit);
        assert_eq!(deleted.status, 204, "{}", deleted.body);
        assert_eq!(
            version(pool, &author).await,
            before + 1,
            "the new member's version is raised"
        );
    })
    .await;
}
