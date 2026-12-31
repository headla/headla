//! The claims of a request against a real database: what Headla adds to them never comes from the claims themselves (issues #1137, #1138).
//!
//! The closest tests are `the_claims_of_existing_callers_keep_their_other_fields` in `crates/services/tests/today.rs` and
//! `a_person_sees_only_rows_with_their_email` in `crates/services/tests/rls.rs`. They cannot be extended: a `Caller` has no place for
//! a `tz` or a `me`, so forged ones can only be given here, where the claims are set.

use super::set;
use headla_core::items::variables::auth_person::FIELDS;
use serde_json::{json, Value};
use sqlx::{Connection, PgConnection};

/// The claims the database holds after `claims` were set, in a project with two people whose settings row the statement `settings` makes.
async fn told(settings: &'static str, claims: &Value) -> Value {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| crate::DEFAULT_DATABASE_URL.into());
    let mut conn = PgConnection::connect(&url).await.unwrap();
    let mut tx = conn.begin().await.unwrap();
    // Tables of this connection alone, which PostgreSQL finds before those of the same name in the schema.
    sqlx::raw_sql(
        "CREATE TEMP TABLE headla_settings (id int, default_time_zone text) ON COMMIT DROP;
         CREATE TEMP TABLE headla_users (id text, email text, first_name text, last_name text) ON COMMIT DROP;
         INSERT INTO headla_users VALUES ('u1', 'ann@example.com', 'Ann', 'Lee'), ('u2', 'bo@example.com', 'Bo', 'Ray')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(settings).execute(&mut *tx).await.unwrap();
    set(&mut tx, claims).await.unwrap();
    sqlx::query_scalar("SELECT current_setting('request.jwt.claims')::jsonb")
        .fetch_one(&mut *tx)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_me_claim_sent_by_the_caller_cannot_replace_the_stored_values() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let stored = json!({"email": "ann@example.com", "first_name": "Ann", "last_name": "Lee"});
    assert!(FIELDS.iter().all(|f| stored[*f].is_string()));
    for (sub, me) in [
        (json!("u1"), Some(stored)),
        (json!("gone"), None),
        (Value::Null, None),
    ] {
        let forged = json!({"sub": sub, "role": "anon", "me": {"email": "bo@example.com", "x": 1}});
        let mut expected = json!({"sub": sub, "role": "anon", "tz": "Asia/Tokyo"});
        if let Some(me) = me {
            expected["me"] = me;
        }
        let settings = "INSERT INTO headla_settings VALUES (1, 'Asia/Tokyo')";
        assert_eq!(told(settings, &forged).await, expected);
    }
}

#[tokio::test]
async fn a_tz_claim_sent_by_the_caller_cannot_replace_the_projects_zone() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let sent = json!({"sub": "gone", "roles": ["editor"], "tz": "Pacific/Kiritimati"});
    for (settings, tz) in [
        (
            "INSERT INTO headla_settings VALUES (1, 'Asia/Tokyo')",
            json!("Asia/Tokyo"),
        ),
        ("INSERT INTO headla_settings VALUES (1, NULL)", Value::Null),
        ("DELETE FROM headla_settings", Value::Null),
    ] {
        let held = told(settings, &sent).await;
        let expected = json!({"sub": "gone", "roles": ["editor"], "tz": tz});
        assert_eq!(held, expected, "{settings}");
    }
}
