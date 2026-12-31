//! Every form of a date that `is_date` accepts is one PostgreSQL reads (issue #1411), so a value that passed the check of its field is
//! never refused by the database.
//!
//! The closest test is `a_date_is_read_to_its_end` in `crates/core/src/time/stamp_tests.rs`, in a crate without a database.

mod common;

use common::config;
use headla_core::time::{is_date, utc_of};
use headla_db::Db;

#[tokio::test]
async fn postgresql_reads_every_form_of_a_date_that_is_accepted() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_date_forms_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let clocks = ["09:30", "23:59:60", "09:30:00.1", "09:30:00.123456789"];
    let zones = ["", "Z", "z", "+06:30", "-0800", "+00", "+15:59", "-15:59"];
    let mut forms = vec!["0001-01-01".to_string(), "9999-12-31".into()];
    for (clock, zone) in clocks.iter().flat_map(|c| zones.map(|z| (c, z))) {
        forms.extend(["T", "t", " "].map(|between| format!("2024-02-29{between}{clock}{zone}")));
    }
    let mut refused = vec![];
    for form in &forms {
        assert!(is_date(form), "{form}");
        let read = sqlx::query("SELECT CAST($1::text AS timestamptz)").bind(form);
        if let Err(e) = read.execute(&db.pool).await {
            refused.push(format!("{form}: {e}"));
            continue;
        }
        // Issue #1936: a draft holds the moment in UTC, which is the one PostgreSQL reads (it rounds what is finer than a microsecond).
        let utc = utc_of(form).unwrap_or_default();
        let near = "SELECT abs(extract(epoch FROM $1::text::timestamptz - $2::text::timestamptz)) <= 0.000001";
        let near = sqlx::query_scalar::<_, bool>(near).bind(form).bind(&utc);
        if !near.fetch_one(&db.pool).await.unwrap_or(false) {
            refused.push(format!("{form} is not {utc}"));
        }
    }
    db.drop_schema().await;
    assert_eq!(refused, Vec::<String>::new());
}
