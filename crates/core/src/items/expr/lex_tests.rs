//! Tests of the reader of a formula at its limits: the largest formula it takes and the first one it refuses.
//!
//! Closest test: `expr_tests::bad_formulas_are_refused_when_read`. It cannot be extended because it goes through the parser, which has
//! limits of its own, and it plants formulas far over each limit; these cases read the text the parser gets, right at the limit.

use super::lex::{rewrite, MAX_DEPTH, MAX_ITEMS, MAX_OPERATORS, MAX_SOURCE};

/// Why `src` is refused, or an empty text when it is taken.
fn refusal(src: &str) -> String {
    rewrite(src)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default()
}

#[test]
fn a_formula_may_be_as_long_as_the_limit_and_no_longer() {
    assert_eq!(refusal(&"a".repeat(MAX_SOURCE)), "");
    assert!(refusal(&"a".repeat(MAX_SOURCE + 1)).contains("longer than 1000 characters"));
}

#[test]
fn a_formula_may_nest_as_deep_as_the_limit_and_no_deeper() {
    let nested = |n: usize| format!("{}a{}", "(".repeat(n), ")".repeat(n));
    assert_eq!(refusal(&nested(MAX_DEPTH)), "");
    assert!(refusal(&nested(MAX_DEPTH + 1)).contains("nests brackets more than 24 deep"));
    // Two more than the limit is refused for its depth too, not only the first step over it.
    assert!(refusal(&nested(MAX_DEPTH + 2)).contains("nests brackets"));
}

#[test]
fn a_formula_may_have_as_many_operators_as_the_limit_and_no_more() {
    let chain = |n: usize| format!("a{}", "+a".repeat(n));
    assert_eq!(refusal(&chain(MAX_OPERATORS)), "");
    assert!(refusal(&chain(MAX_OPERATORS + 1)).contains("more than 48 operators"));
}

#[test]
fn values_outside_every_bracket_are_counted_too() {
    // Closest test: `expr_tests::bad_formulas_are_refused_when_read`, which counts them in a call and a list. Its file is at its size limit.
    let values = |n: usize| vec!["a"; n].join(",");
    assert_eq!(refusal(&values(MAX_ITEMS)), "");
    assert!(refusal(&values(MAX_ITEMS + 1)).contains("more than 16 items"));
}

#[test]
fn only_the_number_of_an_index_stays_whole() {
    assert_eq!(rewrite("a[1]"), Ok("a[1]".into()));
    assert_eq!(rewrite("[1]"), Ok("[1.0]".into()));
    assert_eq!(rewrite("a(1)"), Ok("a(1.0)".into()));
}

#[test]
fn a_quote_with_the_prefix_b_keeps_its_escapes() {
    // `b'...'` is not raw: `\'` does not close it. In `r'...'` a backslash is a letter, so the quote after it closes the text.
    assert_eq!(rewrite(r"b'\''"), Ok(r"b'\''".into()));
    assert_eq!(rewrite(r"r'\'"), Ok(r"r'\'".into()));
    // `br` in either case is raw too, with one quote or three.
    for raw in [r"br'\'", r"bR'\'", r"Br'\'", r#"BR"\""#, r"br'''\'''"] {
        assert_eq!(rewrite(raw), Ok(raw.into()));
    }
    // The language ends a number at the first letter that is not part of it, so the text after it has its prefix.
    assert_eq!(rewrite(r"1r'\'"), Ok(r"1r'\'".into()));
    // A plain text is not raw either.
    assert_eq!(rewrite(r"'\''"), Ok(r"'\''".into()));
}

#[test]
fn a_name_that_starts_like_a_prefix_is_still_a_name() {
    // Closest test: `a_quote_with_the_prefix_b_keeps_its_escapes`, which is about texts; here the letters belong to a name.
    for name in ["br", "bracket", "Br_1+rb", "b+r", "br.b"] {
        assert_eq!(rewrite(name), Ok(name.into()));
    }
    // The language has no prefix `rb`, and a prefix does not end a longer name: a text after such a name keeps its escapes.
    for text in [r"rb'\''", r"abbr'\''", r"br '\''"] {
        assert_eq!(rewrite(text), Ok(text.into()));
    }
}

#[test]
fn a_list_behind_a_bracket_is_an_index_and_behind_an_operator_is_not() {
    assert_eq!(rewrite("a[0][1]"), Ok("a[0][1]".into()));
    assert_eq!(rewrite("f(a)[1]"), Ok("f(a)[1]".into()));
    assert_eq!(rewrite("a+[1]"), Ok("a+[1.0]".into()));
}

#[test]
fn a_slash_at_the_start_is_no_comment() {
    // The reader looks at the letter after the slash only: the parser refuses this formula, the reader does not.
    assert_eq!(rewrite("/a"), Ok("/a".into()));
    assert!(refusal("a //b").contains("no comments"));
}

#[test]
fn an_escape_keeps_its_letter_and_a_text_may_not_end_inside_one() {
    assert_eq!(rewrite(r"'\n'"), Ok(r"'\n'".into()));
    assert!(refusal(r"'a\").contains("not closed with a quote"));
}

#[test]
fn a_whole_number_before_a_dot_is_a_double_and_a_fraction_stays() {
    assert_eq!(rewrite("1.5"), Ok("1.5".into()));
    // No digit follows the dot, or something other than a dot stands before the digit: the number is whole.
    assert_eq!(rewrite("1.a"), Ok("1.0.a".into()));
    assert_eq!(rewrite("1+2"), Ok("1.0+2.0".into()));
}

#[test]
fn only_a_call_of_a_kept_word_gets_another_name() {
    assert_eq!(rewrite("if(a)"), Ok("r_if(a)".into()));
    assert_eq!(rewrite("a.size()"), Ok("a.size()".into()));
    assert_eq!(rewrite("size"), Ok("size".into()));
    assert_eq!(rewrite("lower(a)"), Ok("lower(a)".into()));
}
