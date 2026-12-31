//! Numbers that a whole-number field cannot hold, through the API (issues #2015 and #2038): a value that is sent, the result of a formula or
//! of a `set` rule, and a filter are refused with a 400, and no other number is stored or compared.
//!
//! The closest tests are `a_locked_number_refuses_a_change_of_its_last_digit` (`decimals.rs`), which sends one such value, and
//! `formulas_and_rules_are_enforced_by_the_server` (`calculated_fields.rs`), whose results are small; both files are at the size limit.

mod common;

use common::api::{as_admin, ok};
use common::send;
use headla_testkit::with_env;
use serde_json::{json, Value};

#[tokio::test]
async fn a_number_that_a_whole_number_field_cannot_hold_is_refused_wherever_it_comes_from() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let set = json!({"rules": [{"action": "set", "when": "size > 0", "value": "size * 1000000000000"}]});
        let fields = json!([
            {"field": "size", "type": "decimal"},
            {"field": "serial", "type": "integer"},
            {"field": "worked_out", "type": "integer", "meta": {"formula": "size * 1000000000000"}},
        ]);
        let body = json!({"collection": "stock", "fields": fields});
        ok(&s, "POST", "/collections", &admin, body).await;
        let body = json!({"collection": "ruled", "fields": [
            {"field": "size", "type": "decimal"}, {"field": "given", "type": "integer", "meta": set}]});
        ok(&s, "POST", "/collections", &admin, body).await;

        // 10^28 times 10^12 is 10^40.
        let large = format!("1{}", "0".repeat(28));
        for (uri, item, field) in [
            ("/items/stock", json!({"serial": 9_007_199_254_740_992.0}), "serial"),
            ("/items/stock", json!({"size": large}), "worked_out"),
            ("/items/ruled", json!({"size": large}), "given"),
        ] {
            let refused = send(&s, "POST", uri, Some(&admin), item).await;
            assert_eq!(refused.status, 400, "{field}: {:?}", refused.body);
            assert_eq!(refused.body["errors"][0]["field"], field);
            let left = ok(&s, "GET", uri, &admin, Value::Null).await;
            assert_eq!(left, json!([]), "{field}");
        }

        let made = ok(&s, "POST", "/items/stock", &admin, json!({"size": "2"})).await;
        assert_eq!(made["worked_out"], json!(2_000_000_000_000_i64));
        for (number, status) in [("1e40", 400), ("9007199254740992.0", 400), ("9007199254740991.0", 200), ("2e12", 200)] {
            let filter = format!("%7B%22worked_out%22%3A%7B%22_eq%22%3A{number}%7D%7D");
            let uri = format!("/items/stock?filter={filter}");
            let found = send(&s, "GET", &uri, Some(&admin), Value::Null).await;
            assert_eq!(found.status, status, "{number}: {:?}", found.body);
            let told = found.body.to_string().contains("is not a whole number");
            assert_eq!(told, status == 400, "{number}: {:?}", found.body);
        }
    })
    .await;
}
