//! Row-level security on direct SQL for a member of a role that is based on another one (issue #1128).
//!
//! The closest tests are `direct_sql_sees_only_allowed_rows` and `check_expressions_block_foreign_rows` in `rls.rs`; they read what the
//! demo roles do as they are, and a base planted in them would change what they say.

use super::{count_as, insert_as};
use headla_core::demo::{AUTHOR_ROLE_ID, EDITOR_ROLE_ID};
use headla_core::{Caller, Query};
use headla_services::{NewUser, Origin};
use headla_testkit::{with_env, Env};

const LEAD_PASSWORD: &str = "fixture-key-sierra-3391";
pub(super) const ALL: &str = "SELECT count(*) FROM articles";
pub(super) const CHANGE: &str = "UPDATE articles SET views = 1";

/// A new role without grants, and the access token of a new person who is its only member.
pub(super) async fn lead(env: &Env) -> (String, String) {
    let sys = Caller::system(None);
    let role = env.services.roles.create("Lead", "", &sys).await.unwrap();
    let new = NewUser {
        email: "lead@example.com".into(),
        password: LEAD_PASSWORD.into(),
        first_name: "Lea".into(),
        last_name: "Lead".into(),
        roles: vec![role.clone()],
    };
    env.services.users.create(new, &sys).await.unwrap();
    let auth = &env.services.auth;
    let signed_in = auth.login("lead@example.com", LEAD_PASSWORD, Origin::default());
    (role, signed_in.await.unwrap().access_token)
}

/// Base `role` on `base`, straight in the table. The row policies are not made again: they need no change.
async fn plant_base(env: &Env, role: &str, base: Option<&str>) {
    sqlx::query("UPDATE headla_roles SET based_on = $2 WHERE id = $1")
        .bind(role)
        .bind(base)
        .execute(&env.db.pool)
        .await
        .unwrap();
    env.services.ctx.written().await;
}

/// The caller of the next request with this access token.
pub(super) async fn next_request(env: &Env, token: &str) -> Caller {
    let auth = &env.services.auth;
    auth.authenticate(Some(token), None).await.unwrap()
}

#[tokio::test]
async fn direct_sql_sees_the_rows_the_base_may_read() {
    with_env(true, |env| async move {
        let (role, token) = lead(&env).await;
        let before = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &before, ALL).await, Ok(3), "published only");
        assert_eq!(insert_as(&env, &before, CHANGE).await, Ok(0));
        plant_base(&env, &role, Some(EDITOR_ROLE_ID)).await;
        let who = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &who, ALL).await, Ok(6));
        assert_eq!(insert_as(&env, &who, CHANGE).await, Ok(6));
    })
    .await;
}

#[tokio::test]
async fn direct_sql_obeys_a_deny_of_the_base() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let (role, token) = lead(&env).await;
        let roles = &env.services.roles;
        let barred = roles.create("Barred", "", &sys).await.unwrap();
        for (of, effect) in [(&role, "allow"), (&barred, "deny")] {
            for privilege in ["select", "update"] {
                let set = roles.set_grant(of, "articles", privilege, Some(effect), None, &sys);
                set.await.unwrap();
            }
        }
        let before = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &before, ALL).await, Ok(6));
        assert_eq!(insert_as(&env, &before, CHANGE).await, Ok(6));
        plant_base(&env, &role, Some(&barred)).await;
        let who = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &who, ALL).await, Ok(0));
        assert_eq!(insert_as(&env, &who, CHANGE).await, Ok(0));
    })
    .await;
}

#[tokio::test]
async fn a_check_rule_of_the_base_blocks_a_foreign_row() {
    with_env(true, |env| async move {
        let (role, token) = lead(&env).await;
        let own = "INSERT INTO articles (status, title, author) SELECT 'draft', 'x', id FROM authors WHERE name = 'Lea'";
        let foreign = "INSERT INTO articles (status, title, author) VALUES ('draft', 'x', 2)";
        let before = next_request(&env, &token).await;
        sqlx::query("INSERT INTO authors (name, user_id) VALUES ('Lea', $1::uuid)")
            .bind(&before.user)
            .execute(&env.db.pool)
            .await
            .unwrap();
        let refused = insert_as(&env, &before, own).await;
        assert!(refused.unwrap_err().contains("row-level security"));
        plant_base(&env, &role, Some(AUTHOR_ROLE_ID)).await;
        let who = next_request(&env, &token).await;
        assert_eq!(insert_as(&env, &who, own).await, Ok(1));
        let refused = insert_as(&env, &who, foreign).await;
        assert!(refused.unwrap_err().contains("row-level security"));
    })
    .await;
}

/// The server's answer and the rows, cached reads included, follow the base at once, with the access token the person has.
#[tokio::test]
async fn a_changed_base_takes_effect_on_the_next_request_without_a_new_sign_in() {
    with_env(true, |env| async move {
        let (role, token) = lead(&env).await;
        let bases = [
            (None, 3, false),
            (Some(EDITOR_ROLE_ID), 6, true),
            (Some(AUTHOR_ROLE_ID), 3, false),
            (None, 3, false),
        ];
        for (base, rows, deletes) in bases {
            plant_base(&env, &role, base).await;
            let who = next_request(&env, &token).await;
            let access = env.services.ctx.access().await.unwrap();
            assert_eq!(access.can(&who, "articles", "delete"), deletes, "{base:?}");
            assert_eq!(count_as(&env, &who, ALL).await, Ok(rows), "{base:?}");
            let (items, all) = (&env.services.items, Query::default());
            let (read, _) = items.list("articles", &all, &who).await.unwrap();
            assert_eq!(
                read.as_array().map(Vec::len),
                Some(rows as usize),
                "{base:?}"
            );
        }
    })
    .await;
}
