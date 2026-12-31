//! `rotate_sealed` in the database crate itself: a sealed column writes back only the values that the reseal function
//! changed, and counts them. The closest test is `data_sealed_with_the_old_secret_is_read_with_the_new_one_alone_after_the_rotation`
//! in `crates/server/tests/rotate.rs`; it cannot be extended because it lives in the server crate, and the merge gate's
//! mutation testing runs only the tests of the crate it mutates (here `headla-db`), so a fault in `sealed.rs` was not seen.

mod common;

use common::config;
use headla_core::{Audit, Caller};
use headla_db::{rotate_sealed, Db, Sealed};

/// The reseal function of the test: `stale` becomes `fresh`, any other value is already under the current key.
fn reseal(kind: Sealed, old: &str) -> Result<String, String> {
    assert_eq!(
        kind,
        Sealed::ProviderSecret,
        "only provider secrets are sealed in this schema"
    );
    Ok(if old == "stale" {
        "fresh".into()
    } else {
        old.into()
    })
}

async fn secret_of(db: &Db, id: &str) -> String {
    sqlx::query_scalar("SELECT client_secret_enc FROM headla_auth_providers WHERE id = $1")
        .bind(id)
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_sealed_column_writes_back_only_the_values_that_changed() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_sealed_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    for (id, secret) in [("google", "stale"), ("github", "current")] {
        sqlx::query("INSERT INTO headla_auth_providers (id, client_id, client_secret_enc) VALUES ($1, 'c', $2)")
            .bind(id)
            .bind(secret)
            .execute(&db.pool)
            .await
            .unwrap();
    }
    let audit = Audit::new(&Caller::system(None), "secret_rotated", "settings", "1");
    let queue = format!("{schema}_queue");
    let done = rotate_sealed(&db, &queue, &reseal, audit).await;
    let secrets = (
        secret_of(&db, "google").await,
        secret_of(&db, "github").await,
    );
    db.drop_schema().await;
    let done = done.map(|d| d.provider_secrets).map_err(|e| e.to_string());
    assert_eq!(done, Ok(1), "one secret was sealed again");
    assert_eq!(
        secrets,
        ("fresh".into(), "current".into()),
        "the changed value is written, the other left"
    );
}
