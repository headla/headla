//! Calculated fields on the server's write path, and the data model changes they limit (issue #95), against real PostgreSQL.
//!
//! New file: the closest tests are `crates/services/tests/one_to_one_rules.rs` (same harness, other feature) and the self-test step
//! `calculated_fields` (browser and API, but outside the merge gate's mutation run); no existing service test sets up a formula.

mod sums_common;

use headla_core::time::stamp::iso_of;
use headla_core::FieldType;
use headla_services::FieldPatch;
use headla_testkit::with_env;
use serde_json::json;
use sums_common::{add, field, get, world};

fn now_secs() -> i64 {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(d.map(|d| d.as_secs()).unwrap_or(0)).unwrap_or(0)
}

#[tokio::test]
async fn a_new_item_gets_its_calculated_value_whatever_the_client_sent() {
    with_env(true, |env| async move {
        let sys = world(&env, vec![]).await;
        let body = json!({"a": 2, "b": 3, "c": 99});
        let id = add(&env, &body, &sys).await;
        assert_eq!(
            get(&env, id, "c").await["c"],
            json!(5),
            "the formula won over the 99"
        );
    })
    .await;
}

#[tokio::test]
async fn now_in_a_formula_is_the_moment_of_the_write() {
    with_env(true, |env| async move {
        let when = field("when", FieldType::String, Some("now()"));
        let sys = world(&env, vec![when]).await;
        let before = now_secs();
        let id = add(&env, &json!({"a": 1, "b": 1}), &sys).await;
        let after = now_secs();
        let got = get(&env, id, "when").await["when"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let day = |s: i64| iso_of(s)[..10].to_string();
        assert!(
            got.starts_with(&day(before)) || got.starts_with(&day(after)),
            "{got}"
        );
    })
    .await;
}

#[tokio::test]
async fn a_field_a_formula_reads_cannot_be_deleted_but_the_calculated_one_can() {
    with_env(true, |env| async move {
        let sys = world(&env, vec![]).await;
        let fields = &env.services.schema;
        let refused = fields.delete_field("sums", "a", &sys).await;
        assert!(refused.is_err(), "`a` is read by the formula of `c`");
        fields.delete_field("sums", "c", &sys).await.unwrap();
        fields.delete_field("sums", "a", &sys).await.unwrap();
    })
    .await;
}

// Closest test: `a_field_a_formula_reads_cannot_be_deleted_but_the_calculated_one_can` above; it removes fields and changes none.
#[tokio::test]
async fn a_changed_formula_is_checked_beside_the_fields_it_reads() {
    with_env(true, |env| async move {
        let sys = world(&env, vec![]).await;
        let schema = &env.services.schema;
        let formula = |src: &str| FieldPatch {
            formula: Some(json!(src)),
            ..Default::default()
        };
        let refused = schema
            .update_field("sums", "c", &formula("a * nope"), &sys)
            .await;
        assert!(refused.is_err(), "`nope` is no field");
        schema
            .update_field("sums", "c", &formula("a * b"), &sys)
            .await
            .unwrap();
        let id = add(&env, &json!({"a": 4, "b": 5}), &sys).await;
        assert_eq!(get(&env, id, "c").await["c"], json!(20));
    })
    .await;
}
