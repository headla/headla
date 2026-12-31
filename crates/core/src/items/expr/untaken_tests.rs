//! Tests of a choice inside one side of `&&` or `||`, where the other side may skip its error, and of a branch that asks for the time
//! (issue #1832).
//!
//! Closest tests: `choice_tests::a_branch_that_works_with_some_value_is_allowed`, which has `&&` and `||` inside a branch, and the one
//! before it, with the refusals. They cannot be extended: their file is at its size limit.

use super::choice_tests::check;
use super::{Expression, Kind};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

#[test]
fn a_choice_beside_a_side_that_may_skip_its_error_is_allowed() {
    let allowed = [
        "t == 'x' || (b > 5 ? upper(a) == 'x' : false)",
        "(b > 5 ? upper(a) == 'x' : true) && t != 'x'",
        // The choice is deeper in its side, or in a branch that no sample takes itself.
        "t == 'x' || 1 + (b > 5 ? size(upper(a)) : 1) > 5",
        "if(a > 0, true, t == 'x' || if(yes, upper(a) == 'x', true))",
        // A side that reads no field and always decides skips the error for every item.
        "true || (b > 5 ? upper(a) == 'x' : false)",
        "(b > 5 ? upper(a) == 'x' : true) && 1 == 2",
        // One that asks for the time can have another answer later.
        "now() < '1960-01-01' || (b > 5 ? upper(a) == 'x' : false)",
        "now() > '2000-01-01' || (b > 5 ? upper(a) == 'x' : false)",
    ];
    for src in allowed {
        assert_eq!(check(src).err(), None, "{src}");
    }
}

#[test]
fn a_choice_beside_a_side_that_never_decides_is_refused() {
    let refused = [
        "1 == 1 && (b > 5 ? upper(a) == 'x' : true)",
        "(b > 5 ? upper(a) == 'x' : true) || false",
        "size('x') == 1 && (b > 5 ? upper(a) == 'x' : true)",
    ];
    for src in refused {
        let said = check(src).err().unwrap_or_default();
        assert!(said.contains("upper needs text"), "{src}: {said}");
    }
}

// Closest test: `a_choice_beside_a_side_that_may_skip_its_error_is_allowed`. There the side stands around the choice; here it is inside
// the branch, where the search for the cause judges it.
#[test]
fn a_side_that_asks_for_the_time_may_skip_the_error_of_the_other_one() {
    let allowed = [
        "if(b > 5, now() > '2000-01-01' || upper(a) == 'x', true)",
        "if(b > 5, upper(a) == 'x' && now() < '2000-01-01', true)",
        // The side fails in 1970 itself.
        "if(b > 5, 1 / days_between(now(), '1970-01-01') < 0 || upper(a) == 'x', true)",
    ];
    for src in allowed {
        assert_eq!(check(src).err(), None, "{src}");
    }
}

// Closest test: `choice_tests::a_branch_that_works_with_some_value_is_allowed`, whose file is at its size limit.
#[test]
fn an_error_of_a_part_that_asks_for_the_time_is_in_doubt() {
    let allowed = [
        "if(a > 5, 100 / days_between(now(), '1970-01-01'), 0)",
        "if(a > 5, b / days_between(now(), '1970-01-01'), 0)",
        "if(a > 5, max([1, 100 / hours_between('1970-01-01', now())]), 0)",
        // The time picks a value of another kind in 1970.
        "if(a > 5, upper(now() > '2000-01-01' ? 'x' : 5), 'y')",
    ];
    for src in allowed {
        assert_eq!(check(src).err(), None, "{src}");
    }
}

// Closest test: `choice_tests::an_error_in_a_branch_that_no_sample_takes_is_refused_when_every_value_gives_it`; its file is at its size
// limit.
#[test]
fn an_error_that_has_nothing_to_do_with_the_time_beside_it_is_refused() {
    let refused = [
        ("if(b > 5, upper(5) == string(now()), true)", "upper needs"),
        ("if(b > 5, concat(now(), upper(a)), 'x')", "upper needs"),
        ("if(b > 5, [now(), upper(a)][0], 'x')", "upper needs"),
        // Each branch has to work, whenever the time picks it.
        ("if(now() < '2030-01-01', 1, upper(a))", "upper needs"),
    ];
    for (src, why) in refused {
        let said = check(src).err().unwrap_or_default();
        assert!(said.contains(why), "{src}: {said}");
    }
}

/// The answers of a formula over `a` and `b` (numbers), `t` (a text), `d` (a date) and `j` (json) at moments from 2026 to 2100, for
/// items that take each branch of the formulas below.
fn answers(formula: &Expression) -> Vec<Result<Value, String>> {
    let numbers = [-1, 0, 1, 6].into_iter();
    let pairs = numbers.flat_map(|a| [0, 6].map(|b| (a, b)));
    let items = pairs.flat_map(|(a, b)| {
        ["", "long text"].map(|t| json!({"a": a, "b": b, "t": t, "d": "2026-12-30", "j": [1, 2]}))
    });
    let items: Vec<Map<String, Value>> =
        items.filter_map(|item| item.as_object().cloned()).collect();
    let moments = [1_798_600_000, 2_500_000_000, 4_102_444_800];
    let at = |now| {
        let work_out = move |item| formula.eval(item, now, |_| Kind::Any);
        items.iter().map(work_out)
    };
    let given = moments.into_iter().flat_map(at);
    given.map(|v| v.map_err(|e| e.to_string())).collect()
}

/// Formulas of every kind that are right at every real time; `SINCE` stands for the days since 1970.
const RIGHT: [&str; 24] = [
    // Arithmetic, a comparison, a sign and a yes or no turned around.
    "if(a > 5, a / SINCE + 1, 0)",
    "if(a > 5, 1 / SINCE > 0, false)",
    "if(a > 5, -(1 / SINCE), 0)",
    "if(a > 5, !(1 / SINCE > 2), true)",
    // Functions, one of them called on its value.
    "if(a > 5, round(100 / SINCE, 2), 0)",
    "if(a > 5, coalesce(j, [1])[0] / SINCE, 0)",
    "if(a > 5, hours_between(d, now()), 0)",
    "if(a > 5, upper(now().size() > 5 ? t : 5), 'x')",
    // Lists, maps, an index and a member.
    "if(a > 5, sum([1, 1 / SINCE]), 0)",
    "if(a > 5, [1, 2][now() > '2000-01-01' ? 0 : 7], 0)",
    "if(a > 5, {'new': 1}[now() > '2000-01-01' ? 'new' : 'old'], 0)",
    "if(a > 5, (now() > '2000-01-01' ? {'x': 1} : {'y': 1}).x, 0)",
    // Logic, with the time on either side, on both, and deeper.
    "if(a > 5, upper(b) == 'x' || now() > '2000-01-01', true)",
    "if(a > 5, now() < '2000-01-01' && upper(b) == 'x', true)",
    "if(a > 5, 1 / SINCE > 0 || upper(b) == 'x', true)",
    "if(a > 5, (now() > '2000-01-01' && b == b) || upper(b) == 'x', true)",
    "if(a > 5, !(now() < '2000-01-01') || upper(b) == 'x', true)",
    // A choice in a branch, in a condition and beside a side that decides; `? :` as well.
    "if(a > 5, if(SINCE > 0, 1 / SINCE, 0), 0)",
    "if(if(a > 5, 1 / SINCE > 0, true), 1, 2)",
    "now() > '2000-01-01' || (b > 5 ? upper(a) == 'x' : false)",
    "(b > 5 ? upper(a) == 'x' : true) && false || now() > '2000-01-01'",
    "a > 5 ? (b > 5 ? 1 / SINCE : 1) : 0",
    // With no time at all.
    "if(b != 0, a / b, 0)",
    "if(size(t) > 5, upper(t), 'x')",
];

// Closest test: `an_error_of_a_part_that_asks_for_the_time_is_in_doubt`. It has the cases of one repair; this one has a formula of every
// kind, and shows for each that the search for untaken branches alone could refuse it, and would be wrong.
#[test]
fn a_formula_that_is_right_at_every_real_time_stays_accepted() {
    let known = [
        ("a", Kind::Number),
        ("b", Kind::Number),
        ("t", Kind::Text),
        ("d", Kind::Date),
        ("j", Kind::Json),
    ];
    let known: BTreeMap<String, Kind> = known.map(|(k, v)| (k.to_string(), v)).into();
    for src in RIGHT {
        let src = src.replace("SINCE", "days_between(now(), '1970-01-01')");
        let formula = Expression::parse(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let failed = answers(&formula).into_iter().find_map(Result::err);
        assert_eq!(failed, None, "{src} is not right at every real time");
        let before = formula.check_taken(&known).err();
        assert_eq!(before, None, "{src} was refused before");
        assert_eq!(formula.check(&known).err(), None, "{src}");
    }
}
