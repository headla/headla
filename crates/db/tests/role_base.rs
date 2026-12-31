//! The base of a role in the database (issue #1096): the snapshot reads it, and the table refuses a role that is its own base and
//! the removal of a role that another one is based on. The rows are planted with SQL; the last test saves a base through the repository.
//! The same for the address list of a role (issue #1173), a column of the same table.
//!
//! The closest tests are `an_empty_schema_gets_every_system_table` (`migrations.rs`), which starts one schema several times and is
//! near the 300-line limit, and `shared_row_reads_and_changes_answer_what_they_did` (`repository_rows.rs`), which is about rows of
//! tokens, drafts and collections. Neither has a role of a project nor a refused statement, so they cannot be extended.

mod common;

use common::config;
use headla_core::{ApiError, Audit, Caller, Role, RolePatch};
use headla_db::{Db, PgRoleRepository, RoleRepository};

/// A database in a schema of its own with the role `lead` based on the role `writer`; None when integration tests are skipped.
async fn database(name: &str) -> Option<Db> {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return None;
    }
    let schema = format!("headla_it_base_{name}_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let planted = "INSERT INTO headla_roles (id, name, based_on) VALUES ('writer', 'Writer', NULL), ('lead', 'Lead', 'writer')";
    run(&db, planted).await.unwrap();
    Some(db)
}

async fn run(db: &Db, sql: &'static str) -> Result<(), sqlx::Error> {
    sqlx::query(sql).execute(&db.pool).await.map(|_| ())
}

/// The name of the constraint that refused a statement.
fn refused_by(result: &Result<(), sqlx::Error>) -> Option<&str> {
    let error = result.as_ref().err()?.as_database_error()?;
    error.constraint()
}

#[tokio::test]
async fn the_snapshot_reads_based_on() {
    let Some(db) = database("read").await else {
        return;
    };
    let snapshot = db.load_snapshot().await;
    db.drop_schema().await;
    let snapshot = snapshot.unwrap();
    let base = |id: &str| snapshot.role(id).unwrap().based_on.clone();
    assert_eq!(base("lead").as_deref(), Some("writer"));
    assert_eq!(base("writer"), None);
    assert_eq!(snapshot.base_chain("lead"), ["writer"]);
}

#[tokio::test]
async fn a_role_cannot_be_its_own_base_in_the_database() {
    let Some(db) = database("own").await else {
        return;
    };
    let itself = "UPDATE headla_roles SET based_on = 'writer' WHERE id = 'writer'";
    let refused = run(&db, itself).await;
    db.drop_schema().await;
    assert_eq!(refused_by(&refused), Some("headla_roles_base_is_another"));
}

#[tokio::test]
async fn a_role_that_is_a_base_cannot_be_deleted_in_the_database() {
    let Some(db) = database("delete").await else {
        return;
    };
    let base = "DELETE FROM headla_roles WHERE id = 'writer'";
    let refused = run(&db, base).await;
    // Without the role that is based on it, the same role can go.
    let after = [
        run(&db, "DELETE FROM headla_roles WHERE id = 'lead'").await,
        run(&db, base).await,
    ];
    db.drop_schema().await;
    assert_eq!(refused_by(&refused), Some("headla_roles_based_on_fkey"));
    assert!(after.iter().all(Result::is_ok), "{after:?}");
}

/// The statements of the migration that add the address list, read from the file, so the test runs its text.
fn address_list_migration() -> String {
    let path = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("../../migrations/0001_initial.sql");
    let text = std::fs::read_to_string(path).unwrap();
    let added = |l: &&str| l.starts_with("ALTER TABLE headla_roles ADD") && l.contains("ip_allow");
    text.lines().filter(added).collect::<Vec<_>>().join("\n")
}

// A new test: the closest, `the_snapshot_reads_based_on`, reads roles made after the migrations; this one needs roles from before.
#[tokio::test]
async fn existing_roles_have_an_empty_list_after_the_upgrade() {
    let Some(db) = database("upgrade").await else {
        return;
    };
    run(&db, "ALTER TABLE headla_roles DROP COLUMN ip_allow")
        .await
        .unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(address_list_migration()))
        .execute(&db.pool)
        .await
        .unwrap();
    let upgraded = db.load_snapshot().await;
    run(
        &db,
        "UPDATE headla_roles SET ip_allow = '{203.0.113.0/24,::1}' WHERE id = 'lead'",
    )
    .await
    .unwrap();
    let listed = db.load_snapshot().await;
    // A list the server could not read would leave the role, and so its list, out of the snapshot: the table refuses it.
    let no_text = "UPDATE headla_roles SET ip_allow = ARRAY['::1', NULL] WHERE id = 'lead'";
    let no_text = run(&db, no_text).await;
    let nested = "UPDATE headla_roles SET ip_allow = '{{::1},{::2}}' WHERE id = 'lead'";
    let nested = run(&db, nested).await;
    db.drop_schema().await;
    let (upgraded, listed) = (upgraded.unwrap(), listed.unwrap());
    assert!(upgraded.roles.len() > 2 && upgraded.roles.iter().all(|r| r.ip_allow.is_empty()));
    assert_eq!(
        listed.role("lead").unwrap().ip_allow,
        ["203.0.113.0/24", "::1"]
    );
    assert_eq!(
        refused_by(&no_text),
        Some("headla_roles_ip_allow_is_a_list")
    );
    assert!(nested.is_err(), "a list of lists: {nested:?}");
}

/// The entry of a change of the role `shop`.
fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "roles", "shop")
}

/// Closest test: `the_snapshot_reads_based_on` above, which plants its roles with SQL and saves none.
#[tokio::test]
async fn a_role_is_saved_and_changed_through_its_repository() {
    let Some(db) = database("save").await else {
        return;
    };
    let roles = PgRoleRepository { db: db.clone() };
    let mut role = Role {
        id: "shop".into(),
        name: "Shoppers".into(),
        admin_access: false,
        ..Role::administrator("shop")
    };
    role.key = None;
    role.is_superuser = false;
    let made = roles.upsert(&role, audit("role_created")).await;
    let first = db.load_snapshot().await;
    let patch = RolePatch {
        name: Some("Customers".into()),
        admin_access: Some(true),
        ..Default::default()
    };
    let changed = roles.update("shop", &patch, audit("role_updated")).await;
    let second = db.load_snapshot().await;
    db.drop_schema().await;
    assert_eq!((made, changed), (Ok(()), Ok(true)));
    for (snapshot, want) in [(first, ("Shoppers", false)), (second, ("Customers", true))] {
        let snapshot = snapshot.unwrap();
        let saved = snapshot.role("shop").expect("the role is stored");
        assert_eq!((saved.name.as_str(), saved.admin_access), want);
    }
}

/// Issue #1198. Closest test: `a_change_of_a_role_writes_only_the_values_it_names` below, whose changes are all taken; the two statements
/// the foreign key refuses would make it longer than a function may be.
#[tokio::test]
async fn a_base_is_saved_with_a_role_and_the_table_refuses_a_base_that_is_gone() {
    let Some(db) = database("rebase").await else {
        return;
    };
    let roles = PgRoleRepository { db: db.clone() };
    let audit = || Audit::new(&Caller::system(None), "update", "roles", "lead");
    let based = |id: &str, base: Option<&str>| Role {
        id: id.into(),
        name: id.into(),
        based_on: base.map(String::from),
        ..Default::default()
    };
    let to_gone = RolePatch {
        based_on: Some(Some("gone".into())),
        ..Default::default()
    };
    let gone = [
        roles.update("lead", &to_gone, audit()).await.map(|_| ()),
        roles.upsert(&based("new", Some("gone")), audit()).await,
    ];
    let removed = roles.delete("writer", audit()).await.map(|_| ());
    let mut stored = vec![];
    for (id, base) in [("new", Some("writer")), ("lead", None)] {
        let saved = roles.upsert(&based(id, base), audit()).await;
        let snapshot = db.load_snapshot().await.unwrap();
        stored.push((saved, snapshot.role(id).unwrap().based_on.clone()));
    }
    db.drop_schema().await;
    // Two changes at the same moment: the table refuses, in words, without the name of a system table.
    let no_more = ApiError::field("based_on", "That role doesn't exist any more.");
    assert_eq!(gone, [Err(no_more.clone()), Err(no_more)]);
    let still = ApiError::conflict("Another role is based on this role.");
    assert_eq!(removed, Err(still));
    assert_eq!(stored, [(Ok(()), Some("writer".into())), (Ok(()), None)]);
}

/// Issue #1180. Closest test: `a_role_is_saved_and_changed_through_its_repository` above, which reads two values after one change; this
/// one reads every value after a change of each value alone.
#[tokio::test]
async fn a_change_of_a_role_writes_only_the_values_it_names() {
    let Some(db) = database("patch").await else {
        return;
    };
    let roles = PgRoleRepository { db: db.clone() };
    let audit = || Audit::new(&Caller::system(None), "update", "roles", "shop");
    let mut expected = Role {
        id: "shop".into(),
        name: "Shoppers".into(),
        description: "They buy".into(),
        ..Default::default()
    };
    roles.upsert(&expected, audit()).await.expect("the role");
    macro_rules! set {
        ($($field:ident: $value:expr),*) => { RolePatch { $($field: Some($value),)* ..Default::default() } };
    }
    type Change = (RolePatch, fn(&mut Role));
    let changes: Vec<Change> = vec![
        (set!(key: "shop".into()), |r| r.key = Some("shop".into())),
        (set!(based_on: Some("writer".into())), |r| {
            r.based_on = Some("writer".into())
        }),
        (set!(name: "Buyers".into()), |r| r.name = "Buyers".into()),
        (set!(description: "".into()), |r| r.description.clear()),
        (set!(require_two_factor: true), |r| {
            r.require_two_factor = true
        }),
        (set!(admin_access: true), |r| r.admin_access = true),
        (set!(ip_allow: vec!["::1/128".into()]), |r| {
            r.ip_allow = vec!["::1/128".into()]
        }),
        (set!(), |_| ()),
        (set!(key: "".into()), |r| r.key = None),
        (set!(based_on: None), |r| r.based_on = None),
    ];
    let mut found = vec![];
    let mut wanted = vec![];
    for (patch, set) in changes {
        let saved = roles.update("shop", &patch, audit()).await;
        set(&mut expected);
        wanted.push((Ok(true), Some(expected.clone())));
        found.push((
            saved,
            db.load_snapshot().await.unwrap().role("shop").cloned(),
        ));
    }
    // A policy is no role: the statement does not reach it.
    let sql = "INSERT INTO headla_roles (id, name, kind) VALUES ('p1', 'Reviewing', 'policy')";
    sqlx::query(sql).execute(&db.pool).await.expect("a policy");
    let policy = roles
        .update("p1", &set!(name: "Taken over".into()), audit())
        .await;
    let listed = roles
        .update("p1", &set!(ip_allow: vec!["::1/128".into()]), audit())
        .await;
    db.drop_schema().await;
    assert_eq!(found, wanted);
    assert_eq!((policy, listed), (Ok(false), Ok(false)));
}
