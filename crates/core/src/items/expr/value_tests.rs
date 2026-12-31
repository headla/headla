//! Tests of the values that go into and come out of a formula: how a number is written, how the arguments of a call are read, and
//! how large a result may be.
//!
//! Closest test: `expr_tests::the_functions_of_the_issue`. It cannot be extended because it checks what each function answers for
//! small values; these cases need the readers themselves (`args`, `convert`) or a result at the limit.

use super::args::{exactly, number, numbers};
use super::{convert, text_limit, Expression, Kind, MAX_RESULT_BYTES};
use cel::Value as Cel;
use serde_json::{json, Map, Value};
use std::cell::Cell;

/// The answer of `src` when its field `v` holds `value`.
fn with(src: &str, value: Value) -> Result<Value, String> {
    let item = Map::from_iter([("v".to_string(), value)]);
    Expression::parse(src)
        .and_then(|e| e.eval(&item, 0, |_| Kind::Any))
        .map_err(|e| e.to_string())
}

#[test]
fn a_text_or_list_may_be_as_large_as_the_limit_and_no_larger() {
    let full = json!("x".repeat(MAX_RESULT_BYTES));
    assert_eq!(with("v", full.clone()), Ok(full));
    let over = with("v", json!("x".repeat(MAX_RESULT_BYTES + 1)));
    assert!(over.is_err_and(|e| e.contains("gives more than 65536 bytes")));
    // A list counts with its quotes, commas and brackets.
    let list = with("v", json!(vec!["x".repeat(100); 1000]));
    assert!(list.is_err_and(|e| e.contains("gives more than 65536 bytes")));
}

#[test]
fn a_large_answer_is_written_out_only_up_to_the_limit() {
    // Closest test: `a_text_or_list_may_be_as_large_as_the_limit_and_no_larger`. It sees that a list is refused, not how much of it was
    // written out first.
    struct Parts<'a>(&'a Cell<usize>);
    impl std::fmt::Display for Parts<'_> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let part = "x".repeat(MAX_RESULT_BYTES / 4);
            (0..1000).try_for_each(|_| {
                self.0.set(self.0.get() + 1);
                f.write_str(&part)
            })
        }
    }
    let written = Cell::new(0);
    assert!(!text_limit::fits(&Parts(&written)));
    assert_eq!(written.get(), 5, "four parts fit, the fifth one stops it");
    // The brackets and quotes of a list with one text take four bytes.
    let list = |bytes: usize| json!(["x".repeat(bytes)]);
    let most = MAX_RESULT_BYTES - 4;
    assert_eq!(with("v", list(most)), Ok(list(most)));
    assert!(with("v", list(most + 1)).is_err_and(|e| e.contains("gives more than 65536 bytes")));
}

/// What a formula says when a step of it would build too much text, or when it reads too much.
const TOO_MUCH: &str = "The formula works with too much text: a step may give at most 65536 bytes, and the fields it reads at most \
    16777216 bytes in all.";

#[test]
fn a_step_that_joins_texts_is_refused_before_it_gives_more_than_the_limit() {
    // Closest test: `a_text_or_list_may_be_as_large_as_the_limit_and_no_larger`. There the answer is too large; here a step is, also
    // when the answer would be small.
    let text = |bytes: usize| json!("x".repeat(bytes));
    let refused = Err(TOO_MUCH.to_string());
    for src in [
        "concat(v, v)",
        "v + v",
        "v + v + v",
        "size(v + v)",
        "size(concat(v, v)) > 10",
        "[1, v + v][0]",
        "{'x': v + v}.x",
        "{'x': 1}[v + v]",
        "{v + v: 1}['x']",
        "(v + v).startsWith('x')",
        "'x'.startsWith(v + v)",
        "[v + v][0].size()",
        "{'y': {'x': v + v}.x}.y",
        "string(bytes(v) + bytes(v))",
        // No value in the empty field `b` would make the text shorter.
        "v + v + b",
    ] {
        assert_eq!(with(src, text(40_000)), refused, "{src}");
    }
    let half = MAX_RESULT_BYTES / 2;
    for src in ["concat(v, v)", "v + v", "string(bytes(v) + bytes(v))"] {
        assert_eq!(with(src, text(half)), Ok(text(2 * half)), "{src}");
        assert_eq!(with(src, text(half + 1)), refused, "{src}");
    }
    assert_eq!(with("v + v + v", json!("ab")), Ok(json!("ababab")));
    // A choice works only its own branch out, so a formula can ask for the length first.
    let guarded = "size(v) < 1000 ? v + v : 'long'";
    assert_eq!(with(guarded, text(40_000)), Ok(json!("long")));
}

#[test]
fn a_text_in_other_letters_is_refused_before_it_is_larger_than_the_limit() {
    // Closest test: `a_step_that_joins_texts_is_refused_before_it_gives_more_than_the_limit`, which is at the size limit of a function.
    let refused = Err(TOO_MUCH.to_string());
    let text = |letter: &str, bytes: usize| json!(letter.repeat(bytes / letter.len()));
    for src in ["upper(v)", "lower(v)"] {
        let answer = with(src, text("1", MAX_RESULT_BYTES));
        assert_eq!(answer, Ok(text("1", MAX_RESULT_BYTES)), "{src}");
        let small = format!("size({src}) > 10");
        for src in [src, &small, &format!("{src} + b")] {
            assert_eq!(with(src, text("1", MAX_RESULT_BYTES + 1)), refused, "{src}");
        }
    }
    // Some letters take more bytes in the other case: the text that is made counts, not the one that is read.
    assert_eq!(with("size(upper(v))", text("ΐ", 20_000)), Ok(json!(30_000)));
    assert_eq!(with("size(upper(v))", text("ΐ", 40_000)), refused);
    assert_eq!(with("size(lower(v))", text("İ", 40_000)), Ok(json!(40_000)));
    assert_eq!(with("size(lower(v))", text("İ", 60_000)), refused);
}

#[test]
fn only_reading_a_formula_makes_an_expression() {
    // No other test asks which ways there are to make one. `Default` would give a formula that `parse` never read.
    struct Probe<T>(std::marker::PhantomData<T>);
    trait Without {
        const HAS_DEFAULT: bool = false;
    }
    impl<T> Without for T {}
    impl<T: Default> Probe<T> {
        const HAS_DEFAULT: bool = true;
    }
    let found = (
        Probe::<String>::HAS_DEFAULT,
        Probe::<Expression>::HAS_DEFAULT,
    );
    assert_eq!(found, (true, false));
}

#[test]
fn a_formula_over_a_limit_is_refused_also_when_an_empty_field_makes_it_fail() {
    // Closest test: `a_step_that_joins_texts_is_refused_before_it_gives_more_than_the_limit`, which is at the size limit of a function.
    // `b` is empty. The search for a cause gives up at both sizes for some of these formulas, so the limits do not wait for it.
    for bytes in [40_000, 3_000_000] {
        let text = || json!("x".repeat(bytes));
        for src in [
            "concat(v, v, b)",
            "v + v + b",
            "coalesce(b, v) + v",
            // Another part fails first, because `b` is empty.
            "upper(b) + concat(v, v)",
            "[upper(b), v + v]",
            "{'x': upper(b), 'y': v + v}.y",
            "upper(b) + (b == null ? v + v : 'x')",
            "upper(b) + (b != null ? 'x' : v + v)",
            "upper(b) + (true && size(v + v) > 1 ? 'x' : 'y')",
            "upper(b) + (size(v + v) > 1 || false ? 'x' : 'y')",
            "upper(b) + (size(v + v) > 1 && size(v + v) > 1 ? 'x' : 'y')",
        ] {
            assert_eq!(with(src, text()), Err(TOO_MUCH.to_string()), "{src}");
        }
        // The step is not worked out, or the right value in `b` would skip it.
        for src in [
            "upper(b) + (b == null ? 'x' : v + v)",
            "upper(b) == 'x' ? v + v : 'x'",
            "upper(b) + (false && size(v + v) > 1 ? 'x' : 'y')",
            "upper(b) + (size(v + v) > 1 && false ? 'x' : 'y')",
            "upper(b) + (true || size(v + v) > 1 ? 'x' : 'y')",
            "upper(b) + (size(v + v) > 1 || true ? 'x' : 'y')",
            "upper(b) + (true && false ? v + v : 'y')",
            "upper(b) + (false || true ? 'x' : v + v)",
            "b && size(v + v) > 1",
            "size(v + v) > 1 || b",
        ] {
            assert_eq!(with(src, text()), Ok(Value::Null), "{src}");
        }
    }
    // The answer itself is too large.
    let large = with("coalesce(v, b)", json!("x".repeat(MAX_RESULT_BYTES + 1)));
    assert!(large.is_err_and(|e| e.contains("gives more than 65536 bytes")));
}

#[test]
fn a_plus_of_other_values_stays_the_one_of_the_language() {
    // Closest test: `expr_tests::follows_the_cel_specification`, which has the plus of numbers and texts.
    assert_eq!(with("v + [3]", json!([1, 2])), Ok(json!([1, 2, 3])));
    assert_eq!(with("string(b'a' + b'b')", json!(1)), Ok(json!("ab")));
    let mixed = with("v + 'x'", json!(1));
    assert!(
        mixed.as_ref().is_err_and(|e| e.contains("add")),
        "{mixed:?}"
    );
}

#[test]
fn a_formula_that_reads_too_much_is_refused_before_it_runs() {
    // Closest test: `a_step_that_joins_texts_is_refused_before_it_gives_more_than_the_limit`. Here the input is refused, not a step.
    let megabyte = json!("x".repeat(1_000_000));
    let refused = Err(TOO_MUCH.to_string());
    // As often as a formula of 1000 characters can name a field in calls of `concat`.
    let call = |parts: Vec<String>| format!("concat({})", parts.join(","));
    let sixteen = || call(vec!["v".to_string(); 16]);
    let mut outer = vec![sixteen(); 8];
    outer.push(call(vec![sixteen(); 16]));
    let nested = call(outer);
    assert_eq!(nested.matches('v').count(), 384);
    assert_eq!(with(&nested, megabyte.clone()), refused);
    let item = Map::from_iter([("v".to_string(), megabyte.clone())]);
    let read = Expression::parse(&nested).map(|e| text_limit::input(&e.mentions, &item));
    let from_the_input = read.is_ok_and(|r| r.is_err_and(|e| e.message() == TOO_MUCH));
    assert!(from_the_input, "no step ran");
    // Nothing is joined here: only the input is too large.
    let list = format!("size([{}]) > 1", vec!["v"; 16].join(", "));
    assert_eq!(with(&list, megabyte), Ok(json!(true)));
    assert_eq!(with(&list, json!("x".repeat(1_100_000))), refused);
    // One long text can be measured and compared.
    let long = json!("x".repeat(2_000_000));
    assert_eq!(with("size(v) > 10", long.clone()), Ok(json!(true)));
    assert_eq!(with("v == 'x' || size(v) > 10", long), Ok(json!(true)));
}

#[test]
fn the_input_counts_every_mention_and_the_members_of_a_list() {
    // Closest test: `a_formula_that_reads_too_much_is_refused_before_it_runs`, which is not at the limit.
    let taken = |src: &str, value: Value| {
        let item = Map::from_iter([("v".to_string(), value)]);
        Expression::parse(src).is_ok_and(|e| text_limit::input(&e.mentions, &item).is_ok())
    };
    let most = text_limit::MAX_READ_BYTES;
    let text = |bytes: usize| json!("x".repeat(bytes));
    // Three mentions, one of them with the dot that marks a name of the outermost scope.
    let three = "[v, {'a': .v}.a, v.size()]";
    assert!(taken(three, text(most / 3)));
    assert!(!taken(three, text(most / 3 + 1)));
    assert!(taken("gone + v", text(most)));
    assert!(!taken("gone + v", text(most + 1)));
    let members = most / text_limit::MEMBER_BYTES;
    assert!(taken("v", json!(vec![1; members])));
    assert!(!taken("v", json!(vec![1; members + 1])));
    assert!(!taken("v", json!([[text(most)]])));
    // An object has no meaning in a formula: it reads as empty.
    assert!(taken("v", json!({"a": text(most + 1)})));
}

#[test]
fn a_number_is_written_whole_only_where_every_whole_number_is_exact() {
    assert!(number(5.0).is_ok_and(|n| n.is_i64()));
    assert!(number(-8.9e15).is_ok_and(|n| n.is_i64()));
    assert!(number(9.0e15).is_ok_and(|n| n.is_f64()));
    assert!(number(2.5).is_ok_and(|n| n.is_f64()));
    assert!(number(f64::NAN).is_err());
}

#[test]
fn a_call_with_the_wrong_number_of_values_says_how_many_it_takes() {
    let two = [json!(1), json!(2)];
    assert_eq!(exactly("f", &two, 2), Ok(&two[..]));
    assert_eq!(
        exactly("f", &two, 1),
        Err("f takes 1 value, not 2.".to_string())
    );
    assert_eq!(
        exactly("f", &two[..1], 2),
        Err("f takes 2 values, not 1.".to_string())
    );
}

#[test]
fn one_list_counts_as_its_members() {
    assert_eq!(numbers("sum", &[json!([1, 2, 3])]), Ok(vec![1.0, 2.0, 3.0]));
    assert_eq!(numbers("sum", &[json!(4), json!(5)]), Ok(vec![4.0, 5.0]));
    assert!(numbers("sum", &[json!([1]), json!(2)]).is_err_and(|e| e.contains("got a list")));
}

#[test]
fn whole_numbers_of_the_engine_become_json_numbers() {
    assert_eq!(convert::from_cel(&Cel::Int(-7)), Ok(json!(-7)));
    assert_eq!(convert::from_cel(&Cel::UInt(7)), Ok(json!(7)));
}
