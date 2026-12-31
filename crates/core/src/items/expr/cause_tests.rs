//! Tests of what an empty field excuses (issue #1036), through `Expression::eval`.
//!
//! Closest tests: `an_empty_field_makes_the_formula_empty` and `a_type_error_with_all_fields_filled_is_an_error` in `expr_tests.rs`.
//! They cannot be extended: that file is at its size limit.

use super::{Expression, Kind};
use serde_json::{json, Value};

/// The answer for an item. The fields `year`, `title`, `done` and `due` hold a value of one kind; the others can hold anything.
fn run(src: &str, item: Value) -> Value {
    let item = item.as_object().cloned().unwrap_or_default();
    let kind = |field: &str| match field {
        "year" => Kind::Number,
        "title" => Kind::Text,
        "done" => Kind::Bool,
        "due" => Kind::Date,
        _ => Kind::Any,
    };
    Expression::parse(src)
        .and_then(|e| e.eval(&item, 0, kind))
        .unwrap_or_else(|e| json!(format!("ERR {e}")))
}

#[test]
fn a_formula_that_fails_only_because_a_field_is_empty_is_empty() {
    // Each fails only because `b` is empty: with a value in it, the formula works.
    let only_empty = [
        "upper(b) + 'x'",
        "size(b) + a",
        "sum([a, b])",
        "days_between(day, b)",
        "a > 0 ? upper(b) : 'x'",
        "a > 5 ? 'x' : upper(b)",
        "if(a > 0, upper(b), 'x')",
        // The branch that is not taken has an error of its own.
        "if(a > 0, b, upper(a))",
        "b ? 1 : 2",
        "!b",
        "b && a > 0",
        "b.startsWith('x')",
        "'x' in b",
        "list[b]",
        "{'x': 1, 'y': 2}[b]",
        "b.name",
        "[upper(b)]",
        "{'x': upper(b)}",
        "coalesce(b, gone) + a",
        // The empty field is hidden in an operand that works and is not empty itself.
        "hours_between(day, concat(b, 'T09:30:00+00:00'))",
        "(b == null ? 'none' : b) > 5",
        "coalesce(b, 5) ? 1 : 2",
        "(b == null ? {'x': 1} : {'y': 1}).y",
        "{'x': 1}[coalesce(b, 'none')]",
        // Only the right key or text in `b` helps, which no sample is.
        "[{'x': 1}[b]]",
        "{'y': {'x': 1}[b]}",
        "{'x': 1}[b] + a",
        "sum([b == 'x' ? a : null, a])",
    ];
    all_empty(&only_empty);
}

/// Every formula is empty for an item in which `b`, `c`, `year`, `title`, `done` and `due` are empty.
fn all_empty(formulas: &[&str]) {
    for src in formulas {
        let data = json!({"a": 1, "b": null, "day": "2026-01-01", "flag": false, "word": "soon", "list": [1]});
        assert_eq!(run(src, data), Value::Null, "{src}");
    }
}

#[test]
fn an_answer_that_is_refused_only_because_a_field_is_empty_is_empty() {
    // Closest test: `a_formula_that_fails_only_because_a_field_is_empty_is_empty`. Here the engine gives an answer and Headla refuses it.
    all_empty(&[
        "a / coalesce(b, 0)",
        "a / coalesce(year, 0)",
        "a / coalesce(b, 0) + 1",
        "round(a / coalesce(b, 0))",
        "[a / coalesce(b, 0)]",
        "[a / coalesce(b, 0)][0]",
        "flag ? 0 : a / coalesce(b, 0)",
        // Two empty fields: they work with two different values.
        "a / (coalesce(b, 0) - coalesce(c, 0))",
        "[a / (coalesce(b, 0) - coalesce(c, 0))]",
        "sum([a / (coalesce(b, 0) - coalesce(c, 0))])",
        // Only a year after 5000 helps, which no sample is.
        "sum([a / max(0, coalesce(year, 0) - 5000)])",
    ]);
}

#[test]
fn a_formula_is_empty_when_no_sample_can_tell_whether_a_value_would_help() {
    // Closest test: `a_formula_that_fails_only_because_a_field_is_empty_is_empty`. Here it takes one certain value, not any value.
    all_empty(&[
        // A text built from the empty field: only the right text helps.
        "flag ? 0 : days_between(day, concat(year, '-01-01'))",
        "days_between(day, concat(b, word))",
        "concat(b, word) + 1",
        "concat(year, word) + 1",
        "days_between(day, coalesce(title, 0))",
        // A map built from the empty field.
        "upper({'x': b})",
        // A field of a known kind.
        "days_between(due, coalesce(due, 'none'))",
        "coalesce(done, 0) && a > 0",
        // The empty field picks the value.
        "(year == 7 ? 1 : true) + 1",
        "if(year == 7, 1, true) + 1",
        "round([1, true][coalesce(year, 1)])",
        "coalesce(title == 'x' ? null : true, 1) + 1",
        "sum([title == 'x' ? 1 : 'no'])",
        "{'x': year == 7 ? 1 : true}.x + 1",
        "{'a': true, '1': true, 'none': true, 'x': 1}[coalesce(title, 'none')] + 1",
        // Only a longer list helps.
        "coalesce(b, [1])[1]",
        "[upper(b)][0]",
        "{'x': a / (coalesce(b, 0) - coalesce(c, 0))}.x",
    ]);
}

#[test]
fn a_side_that_an_empty_field_may_skip_does_not_refuse() {
    // Closest test: `a_formula_that_fails_only_because_a_field_is_empty_is_empty`. Here a side has an error of its own, which the other
    // side of `&&` or `||` hides as soon as the empty field holds the right answer (issue #1300).
    all_empty(&[
        "b && upper(a) == 'x'",
        "b || upper(a) == 'x'",
        "done && round(a / 0, 2) > 5",
        "upper(a) == 'x' && b",
        "upper(a) == 'x' || b",
        "a > 0 && b && upper(a) == 'x'",
        "!(b && upper(a) == 'x')",
        "b ? upper(a) == 'x' : false",
        "coalesce(b, 0) && upper(a) == 'x'",
    ]);
}

#[test]
fn an_error_that_an_empty_field_did_not_cause_is_reported() {
    let cases = [
        (
            "coalesce(b, 0) + upper(a)",
            "upper needs text; got a number",
        ),
        ("upper(a) + b", "upper needs text; got a number"),
        ("b + 1 + upper(a)", "upper needs text; got a number"),
        ("[b, upper(a)]", "upper needs text; got a number"),
        ("{'x': b, 'y': upper(a)}", "upper needs text; got a number"),
        (
            "b == null ? upper(a) : 'x'",
            "upper needs text; got a number",
        ),
        (
            "b != null ? 'x' : upper(a)",
            "upper needs text; got a number",
        ),
        ("upper(a).startsWith(b)", "upper needs text; got a number"),
        ("{'x': upper(a)}.x + b", "upper needs text; got a number"),
        ("days_between(b, word)", "days_between needs"),
        ("sum([b, word])", "sum needs numbers"),
        ("round(b, 99)", "round needs"),
        ("list[5] + coalesce(b, 0)", "bounds"),
        ("coalesce(b, 1) / 0", "not a finite number"),
        ("coalesce(b, 1) / 0 + 1", "not a finite number"),
        ("round(coalesce(b, 1) / 0)", "not a finite number"),
        ("[coalesce(b, 1) / 0]", "not a finite number"),
        ("b == null ? a / 0 : 1", "not a finite number"),
        ("(b == null ? 1 : b) / 0", "not a finite number"),
        ("a / 0 + coalesce(b, 0)", "not a finite number"),
        ("coalesce(year, 0) + word", "add"),
        ("sum([coalesce(b, 0), word])", "sum needs numbers"),
        ("[b, 1][5]", "bounds"),
        // A call works out all its arguments, also the one that is not the answer.
        ("coalesce(a, b, upper(a))", "upper needs text; got a number"),
        // `if` works out only the branch it takes, and that one has the error.
        (
            "if(b == null, upper(a), 'x')",
            "upper needs text; got a number",
        ),
        ("size(object) + coalesce(b, 0)", "size needs"),
        ("[b][5]", "bounds"),
        ("b == null ? null + a : 1", "add"),
    ];
    all_reported(&cases);
}

/// Every formula says its error for an item in which `b` and the other fields of a kind are empty.
fn all_reported(cases: &[(&str, &str)]) {
    for (src, want) in cases {
        let data =
            json!({"a": 1, "word": "soon", "object": {"x": 1}, "day": "2026-01-01", "list": [1]});
        let said = run(src, data);
        let said = said.as_str().unwrap_or("no error");
        assert!(
            said.starts_with("ERR ") && said.contains(want),
            "{src}: {said}"
        );
    }
}

#[test]
fn a_side_of_a_condition_that_the_other_side_does_not_skip_is_reported() {
    // Closest test: `an_error_that_an_empty_field_did_not_cause_is_reported`, which is at the size limit of a function.
    let formulas = [
        // The other side is a yes or no now, so it skips nothing, like the condition of a choice.
        "b == null && upper(a) == 'x'",
        "upper(a) == 'x' && b == null",
        "b != null || upper(a) == 'x'",
        "a > 0 && upper(a) == 'x' && b == null",
        // The other side has an error of its own, so no value in `b` makes it skip this one.
        "b + upper(a) && upper(a) == 'x'",
        "(b + upper(a)) && a > 0",
    ];
    all_reported(&formulas.map(|src| (src, "upper needs text; got a number")));
}

#[test]
fn a_long_chain_with_an_empty_field_is_decided_at_once() {
    // Closest test: `an_answer_that_is_refused_only_because_a_field_is_empty_is_empty`; this one needs a time limit, because a chain
    // that is read twice at each step would never end.
    let (done, answers) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let nested = |open: &str, core: &str, close: &str| {
            format!("{}{core}{}", open.repeat(23), close.repeat(23))
        };
        let formulas = [
            format!("b{}", " + 1".repeat(48)),
            format!("a / coalesce(b, 0){}", " + 1".repeat(46)),
            nested("round(", "b", ")"),
            nested("[", "a / coalesce(b, 0)", "]"),
        ];
        let empty = |src: &String| run(src, json!({"a": 1, "b": null})).is_null();
        let _ = done.send(formulas.iter().all(empty));
    });
    let limit = std::time::Duration::from_secs(20);
    assert_eq!(answers.recv_timeout(limit), Ok(true));
}

#[test]
fn an_error_in_a_formula_with_a_large_value_is_looked_for_only_so_long() {
    // Closest test: `an_error_that_an_empty_field_did_not_cause_is_reported`; its values are small. `upper` with two values fails
    // whatever `b` holds, and every try copies the text or the list.
    let said = |data: Value| run("upper(big, b)", data).to_string();
    for (small, large) in [
        (json!("x".repeat(15_000)), json!("x".repeat(40_000))),
        (json!(vec![1; 500]), json!(vec![1; 4_000])),
    ] {
        let small = said(json!({"big": small, "b": null}));
        assert!(small.contains("upper takes 1 value"), "{small}");
        assert_eq!(said(json!({"big": large, "b": null})), "null");
    }
    // A value too large to look into even once; a formula without an empty field still says its error.
    let huge = json!({"big": vec!["x".repeat(1000); 9_000], "b": null});
    let own = run("coalesce(b, 0) + upper(big)", huge.clone());
    assert_eq!(own, Value::Null);
    let filled = run("upper(big)", huge).to_string();
    assert!(filled.contains("upper needs text; got a list"), "{filled}");
}

#[test]
fn a_number_is_tried_with_a_negative_one_a_fraction_and_a_year() {
    // Closest test: `a_formula_is_empty_when_no_sample_can_tell_whether_a_value_would_help`. No formula of today needs one certain
    // number of these, so the list itself is checked.
    assert_eq!(
        json!(Kind::Number.samples()),
        json!([1.0, 0.0, -1.0, 0.5, 2026.0])
    );
}

#[test]
fn a_field_that_can_hold_anything_is_tried_with_an_empty_list_and_one_with_members() {
    // Closest test: `a_number_is_tried_with_a_negative_one_a_fraction_and_a_year`; it reads the samples of one kind.
    let lists: Vec<Value> = super::cause::every_sample()
        .iter()
        .filter_map(|v| super::convert::from_cel(v).ok())
        .filter(Value::is_array)
        .collect();
    assert_eq!(json!(lists), json!([[], [1, 2]]));
}
