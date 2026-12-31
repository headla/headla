//! The SQL of `now`, with and without an offset, in a rule and a filter, and an offset that is refused (issue #1136).

use super::{assert_refused_everywhere, compiles_to};
use serde_json::json;

/// What the refusal of a call says `now` takes.
pub(crate) const TAKES: &str =
    "\"offset\" in minutes, hours or days, such as \"30m\", \"+2h\" or \"-7d\", and no other key";

// The closest test is `the_four_variables_compile_to_the_same_sql_as_before` in `rule_variables.rs`, which holds `now` on a moment under
// one operator; that record stays as it is, and this one adds a text column, where the cast is another.
#[test]
fn plain_now_compiles_as_before() {
    for (field, column) in [("seen", "timestamptz"), ("status", "text")] {
        let edge = format!(r#""articles"."{field}" >= CAST((now()) AS {column})"#);
        compiles_to(&json!({field: {"_gte": {"_fn": "now"}}}), &edge, &edge);
    }
}

// The closest test is `today_with_a_day_offset_compiles` in `today.rs`; `now` moves by hours and minutes too, and by no calendar.
#[test]
fn now_with_an_offset_compiles_to_the_expected_sql() {
    for (offset, interval) in [
        ("-7d", "days => -7"),
        ("+2h", "hours => 2"),
        ("30m", "mins => 30"),
        ("0d", "days => 0"),
    ] {
        let edge = format!(
            r#""articles"."seen" >= CAST((now() + make_interval({interval})) AS timestamptz)"#
        );
        let rule = json!({"seen": {"_gte": {"_fn": "now", "offset": offset}}});
        compiles_to(&rule, &edge, &edge);
    }
}

// The closest test is `today_with_an_hour_offset_is_refused` in `today.rs`; this one asks every operator and the row rule as well.
#[test]
fn now_with_a_bad_offset_is_refused_everywhere() {
    for offset in [json!("-7w"), json!("7d') --"), json!(-7)] {
        let call = json!({"_fn": "now", "offset": offset});
        assert_refused_everywhere("seen", "_gte", &call, &format!("now takes {TAKES}."));
    }
}
