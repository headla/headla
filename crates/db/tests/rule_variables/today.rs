//! The SQL of `today`, with and without an offset, in a rule and a filter, and the offsets that are refused (issue #1137).

use super::{compiles_to, refusal};
use serde_json::json;

/// What the refusal of a call says `today` takes: it tells a person who wrote hours that days are the unit (issue #1166).
pub(crate) const TAKES: &str = "\"offset\" in whole days, such as \"-1d\", and no other key";

// The closest test is `the_four_variables_compile_to_the_same_sql_as_before` in `rule_variables.rs`, whose SQL was recorded before the registry; a
// variable made after it (issue #1137) is no part of that record.
#[test]
fn today_compiles_to_the_expected_sql() {
    let edge = r#""articles"."seen" >= CAST((auth.today()) AS timestamptz)"#;
    compiles_to(&json!({"seen": {"_gte": {"_fn": "today"}}}), edge, edge);
}

// The closest test is `today_compiles_to_the_expected_sql` above; an offset is other SQL: it counts days of the project's calendar,
// so a day of 23 or 25 hours is one day.
#[test]
fn today_with_a_day_offset_compiles() {
    for (offset, days) in [("-1d", "-1"), ("+7d", "7"), ("30d", "30"), ("0d", "0")] {
        let edge = format!(
            "\"articles\".\"seen\" >= CAST((auth.day_start((now() AT TIME ZONE auth.time_zone())::date + {days})) AS timestamptz)"
        );
        let rule = json!({"seen": {"_gte": {"_fn": "today", "offset": offset}}});
        compiles_to(&rule, &edge, &edge);
    }
}

// The closest test is `a_variable_object_with_an_undeclared_key_is_refused` in `rule_variables.rs`, where the key is wrong; here the key is declared
// and its value is not one the variable reads.
#[test]
fn today_with_an_hour_offset_is_refused() {
    for offset in ["-1h", "2h", "30m"] {
        let call = json!({"_fn": "today", "offset": offset});
        assert_eq!(
            refusal(&json!({"seen": {"_gte": call}})),
            format!("today takes {TAKES}."),
            "{offset}"
        );
    }
}
