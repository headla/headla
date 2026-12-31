//! Row-level security on direct SQL, and the server's answer, for a member of a role that has access policies (issue #1327). The links are
//! planted with SQL, also those no request can make (issue #1368 has the requests: `crates/server/tests/access_policy_in_use.rs`).
//!
//! The closest tests are those of `based_roles.rs`, whose helpers these use. They cannot be extended: they show what a base alone gives.

use super::based_roles::{lead, next_request, ALL, CHANGE};
use super::{count_as, insert_as};
use headla_core::demo::{ADMINISTRATOR_ROLE_ID, EDITOR_ROLE_ID};
use headla_core::{Caller, ANON_ROLE, AUTHENTICATED_ROLE};
use headla_testkit::{with_env, Env};
use serde_json::json;

/// A new access policy with these grants on the articles; its id.
async fn policy(env: &Env, name: &str, grants: &[(&str, &str)]) -> String {
    let (roles, sys) = (&env.services.roles, Caller::system(None));
    let id = roles.create_access_policy(name, "", &sys).await;
    let id = id.unwrap().policy.id;
    for (privilege, effect) in grants {
        let set = roles.set_grant(&id, "articles", privilege, Some(effect), None, &sys);
        set.await.unwrap();
    }
    id
}

/// Attach `policy` to `role`, or detach it. The database policies are not made again: they need no change.
async fn link(env: &Env, role: &str, policy: &str, on: bool) {
    let sql = if on {
        "INSERT INTO headla_role_policies (role_id, policy_id) VALUES ($1, $2)"
    } else {
        "DELETE FROM headla_role_policies WHERE role_id = $1 AND policy_id = $2"
    };
    let done = sqlx::query(sql).bind(role).bind(policy);
    let done = done.execute(&env.db.pool).await.unwrap();
    assert_eq!(done.rows_affected(), 1);
    env.services.ctx.written().await;
}

/// May `who` use `privilege` on the articles, by the server's answer?
async fn may(env: &Env, who: &Caller, privilege: &str) -> bool {
    let access = env.services.ctx.access().await.unwrap();
    access.can(who, "articles", privilege)
}

#[tokio::test]
async fn direct_sql_sees_the_rows_an_attached_policy_allows() {
    with_env(true, |env| async move {
        let (role, token) = lead(&env).await;
        let reviewing = policy(
            &env,
            "Reviewing",
            &[("select", "allow"), ("update", "allow")],
        )
        .await;
        let before = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &before, ALL).await, Ok(3), "published only");
        assert_eq!(insert_as(&env, &before, CHANGE).await, Ok(0));
        link(&env, &role, &reviewing, true).await;
        let who = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &who, ALL).await, Ok(6));
        assert_eq!(insert_as(&env, &who, CHANGE).await, Ok(6));
        assert!(may(&env, &who, "update").await && !may(&env, &who, "delete").await);
    })
    .await;
}

#[tokio::test]
async fn direct_sql_obeys_a_deny_of_an_attached_policy() {
    with_env(true, |env| async move {
        let (role, token) = lead(&env).await;
        let open = policy(&env, "Open", &[("select", "allow"), ("update", "allow")]).await;
        let barred = policy(&env, "Barred", &[("select", "deny"), ("update", "deny")]).await;
        link(&env, &role, &open, true).await;
        let before = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &before, ALL).await, Ok(6));
        assert_eq!(insert_as(&env, &before, CHANGE).await, Ok(6));
        link(&env, &role, &barred, true).await;
        let who = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &who, ALL).await, Ok(0));
        assert_eq!(insert_as(&env, &who, CHANGE).await, Ok(0));
        assert!(!may(&env, &who, "select").await && !may(&env, &who, "update").await);
    })
    .await;
}

#[tokio::test]
async fn a_row_rule_of_an_attached_policy_limits_the_rows() {
    with_env(true, |env| async move {
        let (role, token) = lead(&env).await;
        let id = policy(&env, "Reviewing", &[("update", "allow"), ("select", "allow")]).await;
        let sys = Caller::system(None);
        for privilege in ["select", "update"] {
            let rule = json!({"role": id, "collection": "articles", "privilege": privilege, "name": "drafts",
                "using": {"status": {"_eq": "draft"}}});
            let roles = &env.services.roles;
            roles.save_row_policy(None, &rule, &sys).await.unwrap();
        }
        link(&env, &role, &id, true).await;
        let who = next_request(&env, &token).await;
        let count = |sql: &'static str| count_as(&env, &who, sql);
        let all_drafts = "SELECT count(*) FROM articles WHERE status = 'draft'";
        let drafts = count_as(&env, &sys, all_drafts).await.unwrap();
        assert!((1..3).contains(&drafts), "{drafts}: some rows, not all");
        assert_eq!(count(all_drafts).await, Ok(drafts));
        // The public reads the three published ones, and no rule of the policy opens the others.
        assert_eq!(count(ALL).await, Ok(3 + drafts));
        assert_eq!(insert_as(&env, &who, CHANGE).await, Ok(drafts as u64));
    })
    .await;
}

/// With the access token the person has: attached, detached, attached again; the policy stays while the link does (issue #1368).
#[tokio::test]
async fn detaching_takes_effect_on_the_next_request() {
    with_env(true, |env| async move {
        let (role, token) = lead(&env).await;
        let id = policy(&env, "Reviewing", &[("select", "allow")]).await;
        for on in [true, false, true] {
            link(&env, &role, &id, on).await;
            let who = next_request(&env, &token).await;
            let rows = if on { 6 } else { 3 };
            assert_eq!(count_as(&env, &who, ALL).await, Ok(rows), "attached: {on}");
            assert_eq!(who.held.contains(&id), on);
        }
        let sys = Caller::system(None);
        let remove = || env.services.roles.delete_access_policy(&id, &sys);
        assert_eq!(remove().await.map_err(|e| e.status()), Err(409));
        let who = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &who, ALL).await, Ok(6), "it still counts");
        link(&env, &role, &id, false).await;
        assert_eq!(remove().await, Ok(()));
        let who = next_request(&env, &token).await;
        assert_eq!(count_as(&env, &who, ALL).await, Ok(3));
    })
    .await;
}

/// Neither the editor's grants nor the rights of the administrator come along.
#[tokio::test]
async fn a_planted_link_to_a_role_in_place_of_a_policy_gives_nothing() {
    with_env(true, |env| async move {
        let (role, token) = lead(&env).await;
        let id = policy(&env, "Reviewing", &[("select", "allow")]).await;
        for (of, to) in [
            (role.as_str(), EDITOR_ROLE_ID),
            (&role, ADMINISTRATOR_ROLE_ID),
            (&id, EDITOR_ROLE_ID),
            (&id, &id),
        ] {
            link(&env, of, to, true).await;
        }
        let snap = env.db.load_snapshot().await.unwrap();
        assert_eq!(snap.role_policies, [], "the loader drops them");
        let who = next_request(&env, &token).await;
        assert!(who.held.is_empty() && !who.superuser, "{who:?}");
        assert_eq!(count_as(&env, &who, ALL).await, Ok(3));
        assert_eq!(insert_as(&env, &who, CHANGE).await, Ok(0));
        assert!(!may(&env, &who, "update").await);
    })
    .await;
}

#[tokio::test]
async fn a_planted_link_on_the_public_role_gives_nothing() {
    with_env(true, |env| async move {
        let (_, token) = lead(&env).await;
        let id = policy(&env, "Open", &[("select", "allow"), ("update", "allow")]).await;
        for built_in in [ANON_ROLE, AUTHENTICATED_ROLE] {
            link(&env, built_in, &id, true).await;
        }
        for who in [Caller::anon(), next_request(&env, &token).await] {
            assert!(who.held.is_empty(), "{who:?}");
            assert_eq!(count_as(&env, &who, ALL).await, Ok(3), "published only");
            assert!(!may(&env, &who, "update").await);
        }
        let visitor = env.services.auth.authenticate(None, None).await.unwrap();
        assert!(visitor.held.is_empty(), "{visitor:?}");
    })
    .await;
}
