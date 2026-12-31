//! A change of the permissions or of the data model whose client goes away right after the save (issue #1844): the database policies and the
//! permissions of the process are those of the saved change all the same. So are the permissions after a change that needs no rebuild
//! (issue #1872).
//!
//! The closest tests are those of `rls/rebuilds.rs`, about rebuilds that meet each other. They cannot be extended: every request there is
//! waited for, and these need services whose cache stops right after the save.

use headla_access::Access;
use headla_core::{ApiError, ApiResult, Caller, Field, FieldType, RolePatch};
use headla_db::Purpose;
use headla_services::{Origin, Services, UserPatch};
use headla_testkit::{with_env, Env, EDITOR_PW};
use serde_json::json;
use std::time::Duration;

/// Every generated policy of the project, in order.
async fn generated(env: &Env) -> Vec<String> {
    let all = "SELECT concat_ws(' ', tablename, policyname, cmd, roles, qual, with_check) FROM pg_policies
        WHERE schemaname = current_schema() ORDER BY 1";
    let all = sqlx::query_scalar(all).fetch_all(&env.db.pool).await;
    all.unwrap()
}

/// `change` is given up when it is saved. Then the policies become those that a rebuild makes from what is stored, and the services answer
/// with permissions for which `new` is true.
async fn reaches_the_policies<T: std::fmt::Debug>(
    env: &Env,
    change: impl AsyncFnOnce(&Services) -> ApiResult<T>,
    new: impl Fn(&Access) -> bool,
) {
    let before = generated(env).await;
    // The rebuild comes before the message of the change. The policies are read only after it: reading them locks the tables that they
    // name, as a rebuild does, in another order.
    env.reaches_the_permissions(change, new).await;
    let made = generated(env).await;
    env.services.sync_policies().await.unwrap();
    assert_ne!(before, generated(env).await, "the change needs a rebuild");
    assert_eq!(
        made,
        generated(env).await,
        "the policies are not the new ones"
    );
}

#[tokio::test]
async fn a_grant_taken_away_leaves_the_policies_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let taken = async |s: &Services| {
            let sys = Caller::system(None);
            let roles = &s.roles;
            roles
                .set_grant("editor", "articles", "update", None, None, &sys)
                .await
        };
        let new = |a: &Access| !a.can(&editor, "articles", "update");
        reaches_the_policies(&env, taken, new).await;
    })
    .await;
}

#[tokio::test]
async fn a_row_policy_reaches_the_policies_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let saved = async |s: &Services| {
            let body = json!({"role": "author", "collection": "articles", "privilege": "select", "name": "Stricter",
                "using": {"id": {"_neq": 987_654}}});
            s.roles.save_row_policy(None, &body, &Caller::system(None)).await
        };
        let new = |a: &Access| a.row_policies.iter().any(|p| p.name == "Stricter");
        reaches_the_policies(&env, saved, new).await;
    })
    .await;
}

#[tokio::test]
async fn a_deleted_role_leaves_the_policies_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let (roles, sys) = (&env.services.roles, Caller::system(None));
        let id = roles.create("Reviewers", "", &sys).await.unwrap();
        let grant = roles.set_grant(&id, "articles", "update", Some("allow"), None, &sys);
        grant.await.unwrap();
        let deleted = async |s: &Services| s.roles.delete(&id, &Caller::system(None)).await;
        reaches_the_policies(&env, deleted, |a| a.role(&id).is_none()).await;
    })
    .await;
}

/// The policies are dropped with the field, so without the rebuild nobody reads anything.
#[tokio::test]
async fn a_deleted_field_leaves_the_policies_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let region = Field::new("region", FieldType::String);
        let made = env.services.schema.create_field("articles", region, &sys);
        made.await.unwrap();
        let body = json!({"role": "author", "collection": "articles", "privilege": "select", "name": "Region",
            "using": {"region": {"_eq": "north"}}});
        let rule = env.services.roles.save_row_policy(None, &body, &sys);
        rule.await.unwrap();
        let deleted = async |s: &Services| {
            let sys = Caller::system(None);
            s.schema.delete_field("articles", "region", &sys).await
        };
        let new = |a: &Access| {
            let articles = a.collection("articles");
            articles.is_some_and(|c| c.field("region").is_none())
        };
        reaches_the_policies(&env, deleted, new).await;
    })
    .await;
}

#[tokio::test]
async fn a_detached_access_policy_leaves_the_permissions_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let (roles, sys) = (&env.services.roles, Caller::system(None));
        let made = roles.create_access_policy("Exports", "", &sys).await;
        let id = made.unwrap().policy.id;
        let attached = roles.attach_access_policy("author", &id, &sys).await;
        attached.unwrap();
        let detached = async |s: &Services| {
            let sys = Caller::system(None);
            s.roles.detach_access_policy("author", &id, &sys).await
        };
        let new = |a: &Access| a.roles_with(&id).next().is_none();
        env.reaches_the_permissions(detached, new).await;
    })
    .await;
}

#[tokio::test]
async fn a_changed_base_of_a_role_reaches_the_permissions_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let based = async |s: &Services| {
            let patch = RolePatch {
                based_on: Some(Some("editor".into())),
                ..RolePatch::default()
            };
            let sys = Caller::system(None);
            s.roles.update("author", &patch, &sys).await
        };
        let new = |a: &Access| a.role("author").is_some_and(|r| r.based_on.is_some());
        env.reaches_the_permissions(based, new).await;
    })
    .await;
}

#[tokio::test]
async fn a_role_taken_from_a_person_leaves_the_permissions_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let id = editor.user.unwrap();
        let taken = async |s: &Services| {
            let patch = UserPatch {
                roles: Some(vec![]),
                ..UserPatch::default()
            };
            s.users.update(&id, &patch, &Caller::system(None)).await
        };
        let new = |a: &Access| !a.snap.user_roles.iter().any(|r| r.user_id == id);
        env.reaches_the_permissions(taken, new).await;
    })
    .await;
}

/// A link that sets the password of the person `id`, whose address is `email`, and makes their account active.
async fn invite_link(env: &Env, id: &str, email: &str) -> &'static str {
    let secret = "fixture-link-tango-5512";
    let made = "INSERT INTO headla_one_time_tokens (token_hash, user_id, purpose, payload, expires)
        VALUES (encode(sha256(convert_to($1, 'UTF8')), 'hex'), $2, $3, $4, now() + interval '10 minutes')";
    let made = sqlx::query(made).bind(secret).bind(id);
    let made = made.bind(Purpose::Invite.as_str()).bind(email);
    made.execute(&env.db.pool).await.unwrap();
    secret
}

/// The roles of a person count once their account is active.
#[tokio::test]
async fn an_accepted_invite_reaches_the_permissions_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let email = "editor@example.com";
        let id = "UPDATE headla_users SET status = 'invited' WHERE email = $1 RETURNING id";
        let id = sqlx::query_scalar::<_, String>(id).bind(email);
        let id = id.fetch_one(&env.db.pool).await.unwrap();
        let link = invite_link(&env, &id, email).await;
        let accepted = async |s: &Services| {
            let password = "fixture-key-uniform-8846";
            s.auth.set_password(link, password, Origin::default()).await
        };
        let new = |a: &Access| a.snap.user_roles.iter().any(|r| r.user_id == id);
        env.reaches_the_permissions(accepted, new).await;
    })
    .await;
}

/// A new name changes nothing of who may do what, so no instance builds its permissions again for it. Here the client stays.
#[tokio::test]
async fn the_other_instances_are_told_of_a_new_status_and_new_roles_but_not_of_a_new_name() {
    with_env(true, |env| async move {
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let id = editor.user.unwrap();
        for (first_name, status, roles, told) in [
            (Some("Edda".into()), None, None, false),
            (None, Some("suspended".into()), None, true),
            (None, None, Some(vec![]), true),
        ] {
            let patch = UserPatch {
                first_name,
                status,
                roles,
                ..UserPatch::default()
            };
            let (services, cache) = env.services_with_held_cache().await;
            let sys = Caller::system(None);
            let change = services.users.update(&id, &patch, &sys);
            let (saved, heard) = cache.stay(change).await;
            assert!(saved.is_ok(), "{saved:?}");
            assert_eq!(heard, told, "{:?} {:?}", patch.status, patch.roles);
        }
    })
    .await;
}

/// The save is a task of its own, and still has the time limit of the request that waits for it. The closest test is
/// `a_session_look_up_and_a_role_change_that_wait_behind_a_lock_are_a_503` in `crates/api/tests/query_time.rs`, about a change that no
/// rebuild follows; with this one it would be longer than a function may be.
#[tokio::test]
async fn a_grant_that_waits_behind_a_lock_for_too_long_is_refused_and_not_saved() {
    with_env(true, |env| async move {
        let limit = Duration::from_secs(1);
        let (services, _connection) = env.services_with_limit(limit);
        let before = env.services.ctx.access().await.unwrap().grants.clone();
        let held = env
            .open_beside("LOCK TABLE headla_grants IN SHARE MODE")
            .await;
        let sys = Caller::system(None);
        let grant =
            services
                .roles
                .set_grant("author", "articles", "delete", Some("deny"), None, &sys);
        let ended = tokio::time::timeout(limit * 20, headla_services::in_request(grant)).await;
        held.rollback().await.unwrap();
        assert_eq!(ended.expect("nothing ended it"), Err(ApiError::TookTooLong));
        env.services.ctx.written().await;
        assert_eq!(env.services.ctx.access().await.unwrap().grants, before);
    })
    .await;
}
