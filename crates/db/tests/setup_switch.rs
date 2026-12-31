//! The setup stores the leaked-password switch with the first superuser, in one transaction (issue #1512), and a second setup is
//! refused. The closest test is `a_role_that_is_a_base_cannot_be_deleted_in_the_database` (`role_base.rs`): it also runs one repository
//! call on a schema of its own, but not the setup, which needs an empty project without a superuser.

mod common;

use common::config;
use headla_core::{ApiResult, Audit, Caller, Role, User};
use headla_db::{Db, PgSetupRepository, SetupRepository};

/// A setup by a person of its own (`id`): a second one repeats no id and no email, so only the rule "there is a superuser" can refuse it.
async fn complete(repo: &PgSetupRepository, id: &str, check_breached: bool) -> ApiResult<bool> {
    let user = User {
        id: id.into(),
        email: format!("{id}@example.com"),
        password_hash: "$argon2id$x".into(),
        status: "active".into(),
        ..Default::default()
    };
    let audit = Audit::new(&Caller::system(None), "create", "project", "setup");
    repo.complete(
        "Shop",
        &user,
        &Role::administrator("admin"),
        check_breached,
        audit,
    )
    .await
}

async fn stored(db: &Db) -> bool {
    sqlx::query_scalar("SELECT check_breached_passwords FROM headla_settings WHERE id = 1")
        .fetch_one(&db.pool)
        .await
        .unwrap_or(false)
}

#[tokio::test]
async fn the_setup_stores_the_switch_once_and_a_second_setup_is_refused() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_setup_switch_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let repo = PgSetupRepository { db: db.clone() };
    assert!(!stored(&db).await, "off before the setup");
    assert!(repo.needs_setup().await.unwrap_or(false));
    let first = complete(&repo, "first", true).await;
    let on = stored(&db).await;
    let needed_after = repo.needs_setup().await.unwrap_or(true);
    let second = complete(&repo, "second", false).await;
    let still_on = stored(&db).await;
    db.drop_schema().await;
    assert_eq!(first, Ok(true), "the first setup is made");
    assert!(on, "the switch of the setup is stored");
    assert!(!needed_after);
    assert_eq!(second, Ok(false), "a second setup is refused");
    assert!(still_on, "a refused setup changes nothing");
}
