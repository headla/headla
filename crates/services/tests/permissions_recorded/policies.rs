//! An access policy that is attached to nothing (issue #1182): whatever it holds, every kind of caller may do exactly what they
//! could before, in the server's answers and by direct SQL.
//!
//! The closest tests are `a_new_grant_shows_in_the_record` and `a_new_deny_shows_in_the_record` (`permissions_recorded.rs`), which
//! show that this record sees one grant of a role. They cannot be extended: they give one grant on the articles and expect a change.

use super::{first_record, permissions};
use headla_core::access::resources;
use headla_core::{Caller, PRIVILEGES};
use headla_testkit::{with_env, Env};
use serde_json::json;

/// A new policy with no permissions; its id.
async fn new_policy(env: &Env) -> String {
    let sys = Caller::system(None);
    let made = env
        .services
        .roles
        .create_access_policy("Reviewing", "", &sys);
    made.await.unwrap().policy.id
}

/// Give the policy `id` the grant `effect` for every privilege on every collection and system area.
async fn give_everything(env: &Env, id: &str, effect: &str) {
    let sys = Caller::system(None);
    let snap = env.db.load_snapshot().await.unwrap();
    let collections = snap.collections.iter().map(|c| c.collection.as_str());
    for area in collections.chain(resources::all().into_iter().map(|r| r.id)) {
        for privilege in PRIVILEGES {
            let roles = &env.services.roles;
            let set = roles.set_grant(id, area, privilege, Some(effect), None, &sys);
            set.await.unwrap();
        }
    }
}

/// The policies of this project first, then their text: `pg_policies` may write out the text of every project's policies, which waits for
/// tables another test is changing and can end in a deadlock.
const NAMING: &str = "WITH mine AS MATERIALIZED (
        SELECT p.* FROM pg_policy p JOIN pg_class c ON c.oid = p.polrelid JOIN pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = $1),
    written AS (SELECT polpermissive, polcmd::text AS command,
        concat(pg_get_expr(polqual, polrelid), pg_get_expr(polwithcheck, polrelid)) AS conditions FROM mine)
    SELECT * FROM written WHERE strpos(conditions, $2) > 0 ORDER BY command";

/// The row-level security policies of the project that name `id`: whether each lets in (else it refuses), its command (`r` reads,
/// `d` deletes) and its conditions.
async fn naming(env: &Env, id: &str) -> Vec<(bool, String, String)> {
    let found = sqlx::query_as(NAMING).bind(&env.schema).bind(id);
    found.fetch_all(&env.db.pool).await.unwrap()
}

/// The record before and after a policy gets the grant `effect` on everything.
async fn before_and_after(env: &Env, effect: &str) -> (String, String) {
    let (callers, before) = first_record(env).await;
    let id = new_policy(env).await;
    give_everything(env, &id, effect).await;
    let collections = env.db.load_snapshot().await.unwrap().collections.len();
    let made = collections * PRIVILEGES.len();
    let found = naming(env, &id).await.len();
    assert_eq!(found, made, "the grants reach the database");
    (before, permissions(env, &callers).await)
}

/// The callers hold a visitor, a person without a role and an editor, among the others.
#[tokio::test]
async fn an_unattached_policy_that_allows_everything_lets_nobody_in() {
    with_env(true, |env| async move {
        let (before, after) = before_and_after(&env, "allow").await;
        assert_eq!(after, before);
    })
    .await;
}

#[tokio::test]
async fn an_unattached_policy_that_denies_everything_refuses_nobody() {
    with_env(true, |env| async move {
        let (before, after) = before_and_after(&env, "deny").await;
        assert_eq!(after, before);
        let reads = "editor | articles | select | server yes | columns all | database rows 6";
        assert!(after.lines().any(|l| l == reads), "{after}");
    })
    .await;
}

/// A policy with a grant and a row rule on it, and a grant to refuse.
async fn a_policy_with_rules(env: &Env) -> String {
    let (id, sys) = (new_policy(env).await, Caller::system(None));
    let roles = &env.services.roles;
    for (privilege, effect) in [("select", "allow"), ("delete", "deny")] {
        let set = roles.set_grant(&id, "articles", privilege, Some(effect), None, &sys);
        set.await.unwrap();
    }
    let rule = json!({"role": id, "collection": "articles", "privilege": "select", "name": "drafts",
        "using": {"status": {"_eq": "draft"}}});
    roles.save_row_policy(None, &rule, &sys).await.unwrap();
    id
}

#[tokio::test]
async fn the_database_policy_of_a_policy_grant_names_the_policy_id() {
    with_env(true, |env| async move {
        let id = a_policy_with_rules(&env).await;
        let found = naming(&env, &id).await;
        let kinds: Vec<_> = found
            .iter()
            .map(|(lets_in, c, _)| (*lets_in, c.as_str()))
            .collect();
        assert_eq!(kinds, [(false, "d"), (true, "r")]);
        let (deny, read) = (&found[0].2, &found[1].2);
        assert!(
            deny.contains("NOT") && deny.contains("auth.roles()"),
            "{deny}"
        );
        assert!(
            read.contains("auth.read_roles()") && read.contains("draft"),
            "{read}"
        );
    })
    .await;
}

#[tokio::test]
async fn removing_a_policy_removes_its_grants_and_their_database_policies() {
    with_env(true, |env| async move {
        let id = a_policy_with_rules(&env).await;
        assert_eq!(naming(&env, &id).await.len(), 2);
        let sys = Caller::system(None);
        env.services
            .roles
            .delete_access_policy(&id, &sys)
            .await
            .unwrap();
        assert_eq!(naming(&env, &id).await.len(), 0);
        let snap = env.db.load_snapshot().await.unwrap();
        assert!(snap.grants.iter().all(|g| g.role_id != id));
        assert!(snap.row_policies.iter().all(|p| p.role_id != id));
    })
    .await;
}
