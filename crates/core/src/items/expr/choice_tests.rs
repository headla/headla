//! Tests of `if(condition, then, otherwise)`, which works out only the branch it takes (issue #1238).
//!
//! Closest test: `expr_tests::the_functions_of_the_issue`, which shows both answers of `if`. It cannot be extended: it has no fields, and
//! its file is at its size limit.

use super::lex::{rewrite, MAX_DEPTH};
use super::{functions, Expression, Kind};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn run(src: &str, item: Value) -> Value {
    let item = item.as_object().cloned().unwrap_or_default();
    Expression::parse(src)
        .and_then(|e| e.eval(&item, 0, |_| Kind::Any))
        .unwrap_or_else(|e| json!(format!("ERR {e}")))
}

#[test]
fn a_guard_against_a_division_by_zero_works() {
    for (b, want) in [(0, json!(0)), (2, json!(3.5))] {
        let item = json!({"a": 7, "b": b});
        for src in ["if(b != 0, a / b, 0)", "if(b == 0, 0, a / b)"] {
            assert_eq!(run(src, item.clone()), want, "{src} with b = {b}");
        }
    }
}

#[test]
fn a_choice_stands_wherever_a_value_does() {
    let item = json!({"a": 7, "b": 0, "t": "word"});
    let cases = [
        // In each place of another choice.
        (
            "if(b != 0, a / b, if(a > 5, 'many', upper(a)))",
            json!("many"),
        ),
        ("if(a > 5, if(b != 0, a / b, -1), upper(a))", json!(-1)),
        ("if(if(b != 0, a / b > 1, true), 1, upper(a))", json!(1)),
        // Beside operators, which do not reach into it.
        ("1 + if(b != 0, a / b, 2) * 3", json!(7)),
        ("if(b == 0, 1, a / b) + 1", json!(2)),
        ("!if(b == 0, true, false) || false", json!(false)),
        // Behind an index, with spaces, and with commas and brackets of its own arguments.
        ("if(b == 0, [4, 5], [a / b])[1]", json!(5)),
        ("if (\n b == 0 , 1 , a / b )", json!(1)),
        ("if(max(a, b) in [7, 8], max(1, 2), upper(a))", json!(2)),
        ("if(true, a > 5 ? 1 : 2, upper(a))", json!(1)),
        // A text stays text, whatever it looks like.
        ("'if(b != 0, a / b, 0)'", json!("if(b != 0, a / b, 0)")),
        ("if(b == 0, 'if(1, 2), 3)', t)", json!("if(1, 2), 3)")),
    ];
    for (src, want) in cases {
        assert_eq!(run(src, item.clone()), want, "{src}");
    }
}

#[test]
fn a_choice_can_ask_for_the_length_of_a_text_first() {
    // Closest test: `value_tests::a_step_that_joins_texts_is_refused_before_it_gives_more_than_the_limit`, which does this with `? :`
    // and is at the size limit of a function.
    let guarded = "if(size(t) < 1000, t + t, 'long')";
    assert_eq!(run(guarded, json!({"t": "ab"})), json!("abab"));
    let long = json!({"t": "x".repeat(40_000)});
    assert_eq!(run(guarded, long), json!("long"));
}

#[test]
fn the_answer_is_a_value_like_that_of_every_function() {
    // The engine counts letters in whole numbers, which do not mix with doubles; a function always gives a double.
    let item = json!({"t": "word"});
    assert_eq!(run("if(true, t.size(), 0) + 1.5", item.clone()), json!(5.5));
    let endless = run("1 / if(true, 1 / 0, 1)", item).to_string();
    assert!(endless.contains("not a finite number"), "{endless}");
}

#[test]
fn a_condition_that_is_no_yes_or_no_keeps_its_message() {
    let cases = [
        ("if(1, 2, 3)", "a number"),
        ("if('x', 2, 3)", "text"),
        ("if(null, 2, 3)", "an empty value"),
        ("if([true], 2, 3)", "a list"),
    ];
    for (src, kind) in cases {
        let want = format!(
            "ERR The formula cannot be worked out: Error executing function 'if': The condition of if must be true or false; got {kind}."
        );
        assert_eq!(run(src, json!({})), json!(want), "{src}");
    }
}

#[test]
fn a_call_that_is_no_choice_is_refused_as_before() {
    for (src, n) in [("if()", 0), ("if(true, 1)", 2), ("if(true, 1, 2, 3)", 4)] {
        let said = run(src, json!({})).to_string();
        let want = format!("if takes 3 values, not {n}.");
        assert!(said.contains(&want), "{src}: {said}");
    }
    // Text that is no formula does not become one.
    for src in [
        "if(,1,2)",
        "if(true,,2)",
        "if(true,1,)",
        "if(true, 1, 2",
        "if(true ? 1, 2 : 3, 4)",
        "if(true, true ? 1, 2 : 3)",
        "if(true, [1), 2]",
    ] {
        let said = run(src, json!({})).to_string();
        assert!(said.contains("cannot be read"), "{src}: {said}");
        // The sentence quotes the call that was written, not the choice it becomes.
        assert!(!said.contains("true, false"), "{src}: {said}");
    }
    let said = run("if(a b, 1, 2)", json!({})).to_string();
    assert!(said.contains("| r_if(a b, 1.0, 2.0)"), "{said}");
}

#[test]
fn only_a_call_of_if_with_three_values_becomes_a_choice() {
    let lazy = "r_if(true, r_if(a, true, false) ? ( b) : ( c), null)";
    assert_eq!(rewrite("if(a, b, c)"), Ok(lazy.into()));
    assert_eq!(rewrite("if(a, b)"), Ok("r_if(a, b)".into()));
    for same in ["max(a, b, c)", "a.if(a, b, c)", "if", "'if(a, b, c)'"] {
        assert_eq!(rewrite(same), Ok(same.into()));
    }
}

/// What `check` says of a formula over the fields `a` and `b` (numbers), `t` (a text), `d` (a date), `yes`, `link` (no sample) and `j` (json).
pub(super) fn check(src: &str) -> Result<Vec<Option<Kind>>, String> {
    let known = [
        ("a", Kind::Number),
        ("b", Kind::Number),
        ("t", Kind::Text),
        ("d", Kind::Date),
        ("yes", Kind::Bool),
        ("link", Kind::Any),
        ("j", Kind::Json),
    ];
    let known: BTreeMap<String, Kind> = known.map(|(k, v)| (k.to_string(), v)).into();
    let formula = Expression::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    formula.check(&known).map_err(|e| e.to_string())
}

#[test]
fn a_formula_gives_the_same_kind_as_before() {
    assert_eq!(check("if(a > 0, a, 0)"), Ok(vec![Some(Kind::Number)]));
    assert_eq!(check("if(a > 5, 1, t)"), Ok(vec![Some(Kind::Text)]));
    assert_eq!(check("if(a > 0, a > 1, t)"), Ok(vec![Some(Kind::Bool)]));
    // A link has no sample, so nothing is known of the answer; of the values a json field can hold, only yes and no work as a condition.
    assert_eq!(check("if(link, 1, 2)"), Ok(vec![None]));
    assert_eq!(check("if(j, 1, 2)"), Ok(vec![Some(Kind::Number); 2]));
    assert!(check("if(a, 1, 2)").is_err_and(|e| e.contains("must be true or false")));
    assert!(check("if(a > 0, a + t, 0)").is_err());
}

// Closest test: `a_formula_gives_the_same_kind_as_before`. It reads the kinds of the branch a sample takes; it is near the size limit
// of a function, and these cases are about the branch no sample takes (issue #1832).
#[test]
fn an_error_in_a_branch_that_no_sample_takes_is_refused_when_every_value_gives_it() {
    let cases = [
        ("if(a > 0, 1, upper(a))", "upper needs text; got a number."),
        ("a > 0 ? 1 : upper(a)", "upper needs text; got a number."),
        ("if(a > 5, upper(a), 1)", "upper needs text; got a number."),
        ("1 + if(a > 0, 1, max(t))", "max needs numbers; got text."),
        (
            "if(a > 0, 1, days_between(d, a))",
            "days_between needs text",
        ),
        ("if(a > 0, 1, a + t)", "cannot be worked out"),
        ("if(a > 0, 1, (a + 1) + t)", "cannot be worked out"),
        ("if(a > 0, 1, coalesce(a, b) + t)", "cannot be worked out"),
        // No field decides whether the other side is worked out.
        ("if(a > 0, true, 1 == 1 && upper(a) == 'x')", "upper needs"),
        ("if(a > 0, 1, concat(t, 'x') * 2)", "cannot be worked out"),
        ("if(a > 0, 1, b / 0)", "not a finite number"),
        ("max(a > 0 ? 1 : b / 0, 2)", "not a finite number"),
        ("sum([a > 0 ? 1 : b / 0])", "not a finite number"),
        // No function takes a map, whatever is in it.
        ("if(a > 0, 1, upper({'x': a}))", "must be a number, text"),
        ("if(a > 0, 1, if(yes, 1))", "if takes 3 values, not 2."),
        // In a choice inside the branch, whichever of its own branches it is.
        ("if(a > 0, 1, if(yes, upper(a), 2))", "upper needs text"),
        ("if(a > 0, 1, if(yes, 2, upper(a)))", "upper needs text"),
        ("if(if(a > 0, true, upper(a)), 1, 2)", "upper needs text"),
        // A json field takes the first branch with some of its values and never the other one.
        (
            "if(size(coalesce(j, [])) > 50, upper(a), 1)",
            "upper needs text",
        ),
        // Nothing is known of the condition, but the branch reads no link.
        ("if(link, 1, upper(a))", "upper needs text"),
    ];
    for (src, why) in cases {
        let said = check(src).err().unwrap_or_default();
        assert!(said.contains(why), "{src}: {said}");
    }
}

// Closest test: the one above, whose table names a refusal for each case.
#[test]
fn a_branch_that_works_with_some_value_is_allowed() {
    let allowed = [
        "if(b != 0, a / b, 0)",
        "if(b == 1, 0, a / (b - 1))",
        "if(a == b, 0, 1 / (a - b))",
        // No sample is the right text, key or place, but a value can be.
        "if(size(t) > 5, days_between(t, d), 0)",
        "if(size(t) > 5, hours_between(d, concat(t, 'T09:30:00+00:00')), 0)",
        "if(size(t) > 5, double(t), 0)",
        "if(t in {'x': 1}, {'x': 1}[t], 0)",
        "if(size(coalesce(j, [])) > 50, j[5], 0)",
        "if(size(coalesce(j, [])) > 50, upper(j), 'x')",
        // Works while the field is empty.
        "if(a != null, 1, upper(coalesce(a, 'x')))",
        // Works while some fields are empty and the others hold a value.
        "if(a != null, 1, coalesce(a, 'none') + t)",
        "if(a != null, 1, coalesce(a, 'none') + coalesce(b, 'none') + t)",
        // One side skips the error, with a value that is not the first sample.
        "if(a > 0, true, !yes || upper(a) == 'x')",
        // One side skips the error, with a value that no sample is.
        "if(a > 0, true, t == 'x' || upper(a) == 'x')",
        "if(a > 0, true, upper(a) == 'x' && t != 'x')",
        // The value of the branch is no answer, but the step around it takes it.
        "(a > 0 ? {'x': 1} : {'x': b}).x",
        "1 / (a > 0 ? 1 : b / 0)",
        // A link can hold anything.
        "if(a > 0, 'x', upper(link))",
        "if(a > 0, 'x', upper(a) + link)",
        // Some values of `j` take the branch: one value that works is enough, as without a choice (issue #1336).
        "if(j == true, 0, upper(a))",
    ];
    for src in allowed {
        assert_eq!(check(src).err(), None, "{src}");
    }
}

#[test]
fn a_branch_that_reads_more_fields_than_the_search_can_try_is_allowed() {
    // Closest test: the one above. Its helper knows seven fields; here the choices of empty fields are too many to try, so the search
    // has to end by itself and count as doubt.
    let (done, answers) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let names: Vec<String> = (0..70).map(|i| format!("f{i}")).collect();
        let known = names.iter().map(|f| (f.clone(), Kind::Number)).collect();
        let sums = names
            .chunks(14)
            .map(|few| format!("sum([{}])", few.join(", ")));
        let sums: Vec<String> = sums.collect();
        // The second choice is judged when nothing is left of the search: an error that asks for the time is in doubt then too.
        let time = "(f0 > 0 ? 1 : size(now() < '2000-01-01' ? 5 : 'x'))";
        let formula = format!("(f0 > 0 ? 1 : 'x' + ({})) + {time}", sums.join(" + "));
        let said = Expression::parse(&formula).and_then(|e| e.check(&known));
        let _ = done.send(said.map_err(|e| e.to_string()));
    });
    let limit = std::time::Duration::from_secs(20);
    assert_eq!(
        answers.recv_timeout(limit),
        Ok(Ok(vec![Some(Kind::Number)]))
    );
}

#[test]
fn choices_may_nest_as_deep_as_the_limit() {
    // Closest test: `lex_tests::a_formula_may_nest_as_deep_as_the_limit_and_no_deeper`. It reads the text only: here the parser and the
    // engine have to take what the reader makes of it, and an empty field must not make the search for a cause endless.
    let nested = |open: &str, core: &str, close: &str| {
        let (open, close) = (open.repeat(MAX_DEPTH), close.repeat(MAX_DEPTH));
        format!("{open}{core}{close}")
    };
    let (done, answers) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let formulas = [
            nested("if(", "yes", ",true,false)"),
            nested("if(yes,", "a", ",0)"),
            nested("if(!yes,0,", "a", ")"),
        ];
        let answer = |item: Value| formulas.each_ref().map(|src| run(src, item.clone()));
        let filled = answer(json!({"yes": true, "a": 3}));
        let empty = answer(json!({"yes": null, "a": 3}));
        let _ = done.send((filled, empty));
    });
    let limit = std::time::Duration::from_secs(20);
    let want = (
        [json!(true), json!(3), json!(3)],
        [Value::Null, Value::Null, Value::Null],
    );
    assert_eq!(answers.recv_timeout(limit), Ok(want));
}

#[test]
fn the_registry_still_lists_if_with_its_help() {
    let shown = functions::shared()
        .get("if")
        .map(|f| (f.signature(), f.about()));
    let about = "The second value when the condition is true, the third when it is false.";
    assert_eq!(shown, Some(("if(condition, then, otherwise)", about)));
}
