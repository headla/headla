//! Tests of the sentence about a formula that cannot be read: what it repeats of a long one.
//!
//! Closest test: `expr_tests::bad_formulas_are_refused_when_read`, which holds one formula of 1000 characters. It cannot be extended with
//! these cases because its file is at its size limit.

use super::{Expression, Kind};
use std::collections::BTreeMap;

const START: &str = "The formula cannot be read: ERROR: <input>:";

/// Why `src` is refused, without the start that every such sentence has.
fn fault(src: &str) -> String {
    let said = Expression::parse(src).err().map(|e| e.to_string());
    let said = said.unwrap_or_default();
    said.strip_prefix(START).unwrap_or(&said).to_string()
}

/// The part of the formula and the mark under the fault: the last two lines.
fn shown(src: &str) -> String {
    let said = fault(src);
    let lines: Vec<&str> = said.lines().collect();
    lines[lines.len().saturating_sub(2)..].join("\n")
}

#[test]
fn a_short_formula_is_told_whole_with_a_mark_under_the_fault() {
    assert_eq!(
        fault("a b"),
        "1:3: Syntax error: extraneous input 'b' expecting <EOF>\n| a b\n| ..^"
    );
    // The line of the fault is told, and none when the fault stands on a line that is not there.
    assert_eq!(shown("a +\n b c\n + d"), "|  b c\n| ...^");
    let after = fault("a\n+\n");
    assert!(after.starts_with("3:1: ") && !after.contains('|'));
}

#[test]
fn a_long_line_is_cut_on_both_sides_of_the_fault() {
    let (a, b) = ("a".repeat(400), "é".repeat(400));
    // One character of 64 stands in the words of the engine, so the line has 63, 31 of them before the fault.
    let part = format!(
        "| …{} ) + '{}…\n| {}^",
        "a".repeat(30),
        "é".repeat(27),
        ".".repeat(32)
    );
    assert_eq!(shown(&format!("{a} ) + '{b}'")), part);
    // At the start of a line nothing is cut before the fault.
    let part = format!("| ) + '{}…\n| ^", "é".repeat(58));
    assert_eq!(shown(&format!(") + '{b}'")), part);
    // A line of exactly the room is told whole, and one character more is cut.
    let whole = |n: usize| shown(&format!(") + '{}'", "é".repeat(n)));
    assert_eq!(whole(57), format!("| ) + '{}'\n| ^", "é".repeat(57)));
    assert_eq!(whole(58), format!("| ) + '{}…\n| ^", "é".repeat(58)));
}

#[test]
fn the_words_of_the_engine_repeat_24_characters_and_the_line_has_40() {
    let (a, first) = ("a".repeat(100), "a".repeat(24));
    let line = format!(
        "\n| …{} {}…\n| {}^",
        "a".repeat(19),
        "a".repeat(20),
        ".".repeat(21)
    );
    let two = fault(&format!("{a} {a}"));
    let said = format!("1:102: Syntax error: extraneous input '{first}…' expecting <EOF>{line}");
    assert_eq!(two, said);
    // The same in each form the engine has for a wrong word.
    let wrong = fault(&format!("f({a} {a}"));
    assert!(wrong.contains(&format!("mismatched input '{first}…' expecting {{'==', ")));
    let missing = fault(&format!("{{{a} {a}"));
    assert!(missing.contains(&format!("missing ':' at '{first}…'\n")));
    let open = fault(&format!("'{a}\n' + b"));
    let quote = format!("token recognition error at: ''{}…'\n", "a".repeat(23));
    assert!(open.contains(&quote));
    let member = fault(&format!("a.'{a}'"));
    let quote = format!("no viable alternative at input '.'{}…'\n", "a".repeat(22));
    assert!(member.contains(&quote));
}

#[test]
fn a_formula_cannot_pass_its_own_words_off_as_those_of_the_engine() {
    let ends = fault(&format!("a \"{}\"", "' expecting ".repeat(9)));
    let quote = "extraneous input '\"' expecting ' expecting…' expecting <EOF>\n";
    assert!(ends.contains(quote));
    let starts = fault(&format!("f(a \"{} extraneous input 'x\"", "é".repeat(100)));
    let quote = format!("mismatched input '\"{}…' expecting {{", "é".repeat(23));
    assert!(starts.contains(&quote));
}

#[test]
fn a_formula_of_wrong_characters_is_refused_with_one_fault() {
    let said = fault(&"#".repeat(1000));
    let line = format!("| {}…\n| ^", "#".repeat(63));
    assert_eq!(
        said,
        format!("1:1: Syntax error: token recognition error at: '#'\n{line}")
    );
    // The error of the grammar is told, not the one of the engine before it, which names no place to repair.
    assert!(fault("a ? b").starts_with("1:6: Syntax error: mismatched input '<EOF>' expecting "));
    // An error that quotes nothing leaves the whole room to the line.
    let said = format!(
        "1:5: invalid argument to has() macro\n| has(a) + {}…\n| ....^",
        "a".repeat(55)
    );
    assert_eq!(fault(&format!("has(a) + {}", "a".repeat(100))), said);
}

#[test]
fn a_formula_that_cannot_be_worked_out_repeats_64_characters_too() {
    let long = "q".repeat(900);
    let said = |src: String| {
        let read = Expression::parse(&src).and_then(|e| e.check(&BTreeMap::new()));
        read.err().map(|e| e.to_string()).unwrap_or_default()
    };
    // The engine quotes a name, a key and a value of the formula: its sentence is cut as a sent text is.
    assert_eq!(
        said(format!("{long}(1)")),
        format!(
            "The formula cannot be worked out: Undeclared reference to '{}…",
            "q".repeat(39)
        )
    );
    for src in [
        format!("{{'a': 1}}.{long}"),
        format!("{{['{long}']: 1}}"),
        format!("'{long}' - 1"),
        format!("bytes('{long}') + 1"),
        format!("{long}{{a: 1}}"),
    ] {
        let said = said(src);
        assert!(said.ends_with('…') && said.chars().count() < 100, "{said}");
    }
    // A sentence that names kinds of values only, or that a function of Headla gives, is told whole.
    let kinds = said(format!("'a'.startsWith(['{long}'])"));
    assert!(kinds.ends_with("no matching overload for 'startsWith' applied to 'string.(list)'"));
    let dates = said(format!("days_between('{long}', '2026-01-01')"));
    assert!(dates.ends_with(&format!("got \"{}…\".", "q".repeat(64))));
}

// The closest test is `expr_tests::check_refuses_an_unknown_field_and_a_type_error`, whose file is at its size limit.
#[test]
fn a_formula_with_an_unknown_field_is_told_20_of_the_fields() {
    let fields = (100..200).map(|n| (format!("f{n}"), Kind::Number));
    let read = Expression::parse("x + 1").and_then(|e| e.check(&fields.collect()));
    let said = read.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(said.contains(" The fields are: f100, f101, "), "{said}");
    assert!(said.ends_with(", f118, f119 and 80 more."), "{said}");
}
