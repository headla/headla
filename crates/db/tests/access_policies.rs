//! Access policies in the database (issue #1118): a policy is a row of `headla_roles` of the kind `policy`, which can hold grants
//! but is never an administrator, and a project from before the column keeps its roles as roles.
//!
//! Closest existing test: `an_empty_schema_gets_every_system_table` in `migrations.rs`, which starts Headla on an empty schema. It
//! cannot be extended: that file is close to its 300-line limit, and these tests need a stored policy.

mod common;
#[path = "common/lock_waits.rs"]
mod lock_waits;

use common::fresh;
use headla_core::{AccessPolicy, AccessPolicyPatch, ApiResult, Audit, Caller, RolePolicy};
use headla_db::{
    Db, PgRoleRepository, PgUserRepository, PolicyDelete, RoleRepository, UserRepository,
};
use lock_waits::someone_waits_for;

fn skip() -> bool {
    std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1")
}

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "access_policies", "p1")
}

fn policy(id: &str, name: &str) -> AccessPolicy {
    AccessPolicy {
        id: id.into(),
        name: name.into(),
        description: "Reads the drafts".into(),
    }
}

async fn run(db: &Db, sql: &'static str) -> Result<u64, sqlx::Error> {
    let done = sqlx::raw_sql(sql).execute(&db.pool).await;
    done.map(|d| d.rows_affected())
}

async fn count(db: &Db, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&db.pool).await.unwrap()
}

#[tokio::test]
async fn a_policy_is_stored_apart_from_the_roles_and_goes_with_its_grants() {
    if skip() {
        return;
    }
    let db = fresh("policy").await;
    let repo = PgRoleRepository { db: db.clone() };
    let first = policy("p1", "Reviewing");
    let made: ApiResult<()> = repo.insert_access_policy(&first, audit("create")).await;
    assert!(made.is_ok(), "{made:?}");
    let same_name = policy("p2", "Reviewing");
    let twice = repo.insert_access_policy(&same_name, audit("create"));
    assert_eq!(twice.await.map_err(|e| e.status()), Err(409));
    run(&db, "INSERT INTO headla_users (id, email, password_hash) VALUES ('ada', 'ada@example.com', 'x');
        INSERT INTO headla_user_roles (user_id, role_id) VALUES ('ada', 'p1');
        INSERT INTO headla_grants (role_id, collection, privilege) VALUES ('p1', 'headla:roles', 'select');
        INSERT INTO headla_roles (id, name, based_on) VALUES ('r1', 'Reviewer', 'p1')")
        .await
        .unwrap();
    let chain = db.load_snapshot().await.unwrap().base_chain("r1");
    assert_eq!(chain, Vec::<String>::new(), "a policy is no base");
    run(&db, "DELETE FROM headla_roles WHERE id = 'r1'")
        .await
        .unwrap();
    let snap = db.load_snapshot().await.unwrap();
    assert_eq!(snap.policies, [first]);
    assert!(
        snap.role("p1").is_none() && snap.roles.len() == 2,
        "{:?}",
        snap.roles
    );
    assert!(snap.user_roles.is_empty(), "{:?}", snap.user_roles);
    let people = PgUserRepository { db: db.clone() };
    assert_eq!(people.roles("ada").await.unwrap(), Vec::<String>::new());
    let rename = |name: &str| AccessPolicyPatch {
        name: Some(name.into()),
        description: None,
    };
    let to = rename("Proofreading");
    let changed = repo.update_access_policy("p1", &to, audit("update"));
    let renamed = policy("p1", "Proofreading");
    assert_eq!(changed.await, Ok(Some(renamed.clone())), "only the name");
    assert_eq!(db.load_snapshot().await.unwrap().policies, [renamed]);
    // A role is not reached through the policy statements, and a write that reaches no policy is not logged.
    let anon = headla_core::ANON_ROLE;
    let to = rename("Taken over");
    let taken = repo.update_access_policy(anon, &to, audit("update"));
    assert_eq!(taken.await, Ok(None));
    assert_eq!(
        repo.delete_access_policy(anon, audit("delete")).await,
        Ok(PolicyDelete::Missing)
    );
    assert_eq!(
        repo.delete_access_policy("p1", audit("delete")).await,
        Ok(PolicyDelete::Deleted)
    );
    let left =
        "SELECT (SELECT count(*) FROM headla_grants) + (SELECT count(*) FROM headla_user_roles)";
    assert_eq!(count(&db, left).await, 0, "its grants go with it");
    assert_eq!(count(&db, "SELECT count(*) FROM headla_roles").await, 2);
    let logged = "SELECT count(*) FROM headla_activity WHERE collection = 'access_policies'";
    assert_eq!(count(&db, logged).await, 3);
    db.drop_schema().await;
}

#[tokio::test]
async fn a_policy_cannot_be_an_administrator_in_the_database() {
    if skip() {
        return;
    }
    let db = fresh("policy_plain").await;
    run(
        &db,
        "INSERT INTO headla_roles (id, name, kind) VALUES ('p1', 'Reviewing', 'policy')",
    )
    .await
    .unwrap();
    for sql in [
        "UPDATE headla_roles SET is_superuser = true WHERE id = 'p1'",
        "UPDATE headla_roles SET require_two_factor = true WHERE id = 'p1'",
        "INSERT INTO headla_roles (id, name, kind, is_superuser) VALUES ('p2', 'Root', 'policy', true)",
    ] {
        let refused = run(&db, sql).await.map_err(|e| e.to_string());
        let named = matches!(&refused, Err(e) if e.contains("headla_policy_is_plain"));
        assert!(named, "{sql}: {refused:?}");
    }
    let other = run(
        &db,
        "UPDATE headla_roles SET kind = 'group' WHERE id = 'p1'",
    )
    .await;
    assert!(other.is_err(), "a row is a role or a policy");
    db.drop_schema().await;
}

/// The two statements of the migration run on a table without them, with the roles of an older project in it.
#[tokio::test]
async fn existing_roles_are_roles_after_the_upgrade() {
    if skip() {
        return;
    }
    let path = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("../../migrations/0001_initial.sql");
    let text = std::fs::read_to_string(path).unwrap();
    let from = text
        .find("ALTER TABLE headla_roles ADD COLUMN kind")
        .unwrap();
    let last = text.find("ADD CONSTRAINT headla_policy_is_plain").unwrap();
    let to = last + text[last..].find(';').unwrap() + 1;
    let db = fresh("policy_upgrade").await;
    run(&db, "ALTER TABLE headla_roles DROP COLUMN kind;
        INSERT INTO headla_roles (id, name, is_superuser, require_two_factor) VALUES ('r1', 'Root', true, true), ('r2', 'Editor', false, false)")
        .await
        .unwrap();
    let upgrade = sqlx::AssertSqlSafe(text[from..to].to_string());
    sqlx::raw_sql(upgrade).execute(&db.pool).await.unwrap();
    assert_eq!(
        count(&db, "SELECT count(*) FROM headla_roles WHERE kind = 'role'").await,
        4
    );
    let snap = db.load_snapshot().await.unwrap();
    assert_eq!((snap.roles.len(), snap.policies.len()), (4, 0));
    db.drop_schema().await;
}

/// A project with the role `r1` ("Lead") and the policy `p1`, and the link of the two (not stored).
async fn role_and_policy(name: &str) -> (Db, PgRoleRepository, RolePolicy) {
    let db = fresh(name).await;
    let sql = "INSERT INTO headla_roles (id, name, kind) VALUES ('r1', 'Lead', 'role'), ('p1', 'Reviewing', 'policy')";
    run(&db, sql).await.unwrap();
    let link = RolePolicy {
        role_id: "r1".into(),
        policy_id: "p1".into(),
    };
    (db.clone(), PgRoleRepository { db }, link)
}

const LINKS: &str = "SELECT count(*) FROM headla_role_policies";
const LOGGED: &str = "SELECT count(*) FROM headla_activity WHERE collection = 'access_policies'";

/// Issue #1368. Closest test: `a_policy_is_stored_apart_from_the_roles_and_goes_with_its_grants` above, whose policy no role has.
#[tokio::test]
async fn a_link_is_stored_once_and_a_policy_with_a_link_stays() {
    if skip() {
        return;
    }
    let (db, repo, link) = role_and_policy("policy_links").await;
    let attach = || repo.attach_access_policy(&link, audit("update"));
    let detach = || repo.detach_access_policy(&link, audit("update"));
    let delete = || repo.delete_access_policy("p1", audit("delete"));
    assert_eq!((attach().await, attach().await), (Ok(true), Ok(false)));
    assert_eq!(count(&db, LINKS).await, 1);
    let in_use = PolicyDelete::InUse(vec!["Lead".into()]);
    assert_eq!(delete().await, Ok(in_use));
    assert_eq!(count(&db, LINKS).await, 1, "nothing is removed");
    assert_eq!((detach().await, detach().await), (Ok(true), Ok(false)));
    assert_eq!(count(&db, LINKS).await, 0);
    assert_eq!(count(&db, LOGGED).await, 2, "only what changed is logged");
    assert_eq!(delete().await, Ok(PolicyDelete::Deleted));
    // The service saw the policy, and another request removed it meanwhile.
    assert_eq!(attach().await.map_err(|e| e.status()), Err(404));
    db.drop_schema().await;
}

/// A role gets the policy while the delete runs: the delete waits for it and is refused, so no deny goes without a word.
#[tokio::test]
async fn a_policy_that_is_attached_beside_its_delete_stays() {
    if skip() {
        return;
    }
    let (db, repo, _) = role_and_policy("policy_race").await;
    let mut other = db.pool.begin().await.unwrap();
    let sql = "INSERT INTO headla_role_policies (role_id, policy_id) VALUES ('r1', 'p1')";
    sqlx::query(sql).execute(&mut *other).await.unwrap();
    let delete =
        tokio::spawn(async move { repo.delete_access_policy("p1", audit("delete")).await });
    // Wait until the delete stands at the row the other transaction holds.
    let waits = "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'
        AND pg_blocking_pids(pid) @> ARRAY[$1::int]";
    let holder: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *other)
        .await
        .unwrap();
    for _ in 0..500 {
        let waiting = sqlx::query_scalar::<_, i64>(waits).bind(holder);
        if waiting.fetch_one(&db.pool).await.unwrap() > 0 || delete.is_finished() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(!delete.is_finished(), "the delete waits");
    other.commit().await.unwrap();
    let in_use = PolicyDelete::InUse(vec!["Lead".into()]);
    assert_eq!(delete.await.unwrap(), Ok(in_use));
    assert_eq!(count(&db, LINKS).await, 1);
    db.drop_schema().await;
}

/// Issue #1408: the permissions are read as they are at one moment, so a grant never comes without its role or policy. The closest test
/// is `a_policy_is_stored_apart_from_the_roles_and_goes_with_its_grants`, whose changes are all committed before a read starts; here
/// another request makes a policy and its grant after the read of the policies and before that of the grants.
#[tokio::test]
async fn a_policy_made_while_the_permissions_are_read_does_not_leave_its_grant_alone() {
    if skip() {
        return;
    }
    let db = fresh("policy_moment").await;
    let mut other = db.begin().await.unwrap();
    // The read stops at the grants, with the roles and policies behind it, until this transaction ends.
    let made = "LOCK TABLE headla_grants IN ACCESS EXCLUSIVE MODE;
        INSERT INTO headla_roles (id, name, kind) VALUES ('p1', 'Reviewing', 'policy');
        INSERT INTO headla_grants (role_id, collection, privilege) VALUES ('p1', 'headla:roles', 'select')";
    sqlx::raw_sql(made).execute(&mut *other).await.unwrap();
    let request = async {
        someone_waits_for(&db.pool, "headla_grants").await;
        other.commit().await.unwrap();
    };
    let (during, ()) = tokio::join!(db.load_snapshot(), request);
    let after = db.load_snapshot().await;
    db.drop_schema().await;
    let seen = [during, after].map(|snap| {
        let snap = snap.unwrap();
        let holders = snap.grants.into_iter().map(|g| g.role_id);
        let holders = holders.filter(|holder| holder == "p1").count();
        (snap.policies.len(), holders)
    });
    assert_eq!(seen, [(0, 0), (1, 1)], "(policies, grants of the policy)");
}
