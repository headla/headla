//! Tests of the rule of a number box: what is typed, what is said, and what the keys and the steppers set.

use super::*;

fn rule(min: Option<&str>, max: Option<&str>, grid: Grid) -> NumberRule {
    NumberRule {
        min: min.map(String::from),
        max: max.map(String::from),
        grid,
    }
}

fn percent(grid: Grid) -> NumberRule {
    rule(Some("0"), Some("100"), grid)
}

fn fives() -> Grid {
    Grid::Steps("5".into())
}

#[test]
fn a_typed_number_is_judged_by_the_rules_of_the_locale() {
    let read = |text, decimal| percent(Grid::Any).read(text, decimal);
    assert_eq!(read(" ", ','), Check::Empty);
    assert_eq!(read("1,5", ','), Check::Valid("1.5".into()));
    assert_eq!(
        read("1.50", '.'),
        Check::Valid("1.50".into()),
        "every place typed"
    );
    assert_eq!(
        read("100", ','),
        Check::Valid("100".into()),
        "the limit itself is inside"
    );
    assert_eq!(
        read("1.500", ','),
        Check::Outside("1500".into()),
        "1500 in German, never 1.5"
    );
    assert_eq!(read("250,5", ','), Check::Outside("250.5".into()));
    assert_eq!(read("-1", '.'), Check::Outside("-1".into()));
    for text in ["4-2", "abc", "-", "1e1", "inf", "NaN"] {
        assert_eq!(read(text, '.'), Check::Invalid, "{text}");
        assert_eq!(
            Decimal::parse(text),
            None,
            "a form cannot read {text} as a number either"
        );
    }
}

// The closest test is `a_typed_number_is_judged_by_the_rules_of_the_locale`; its rule takes every number between the limits, and this
// one is about the numbers between two values.
#[test]
fn a_number_between_two_values_is_wrong_and_never_moved_to_one() {
    let read = |grid, text| percent(grid).read(text, '.');
    assert_eq!(read(Grid::Whole, "12.5"), Check::Outside("12.5".into()));
    assert_eq!(read(Grid::Whole, "12.0"), Check::Valid("12".into()));
    assert_eq!(read(Grid::Whole, "12"), Check::Valid("12".into()));
    for wrong in ["4", "42", "7.4"] {
        assert_eq!(
            read(fives(), wrong),
            Check::Outside(wrong.into()),
            "{wrong}"
        );
    }
    assert_eq!(read(fives(), "40.0"), Check::Valid("40".into()));
    let from = rule(Some("3"), Some("20"), fives());
    assert!(from.takes("8") && from.takes("3") && !from.takes("5"));
    assert!(from.takes("20"), "the end of the scale is a value");
    assert!(!from.takes("25") && !from.takes("-2"));
    let tenths = rule(Some("0"), Some("1"), Grid::Steps("0.1".into()));
    assert!(tenths.takes("0.3") && !tenths.takes("0.35"));
    let odd = rule(Some("0"), Some("9.5"), Grid::Whole);
    assert!(!odd.takes("9.5"), "a limit is no whole number by itself");
}

#[test]
fn a_form_does_not_save_a_number_outside_the_limits_or_text() {
    let any = |min, max| rule(min, max, Grid::Any);
    for fine in ["", " ", "0", "42.5", "100"] {
        assert_eq!(percent(Grid::Any).problem(fine, "Price"), None, "{fine}");
    }
    assert_eq!(any(None, None).problem("1500", "Price"), None, "no limits");
    let said = |text: &str, rule: NumberRule, sentence: &str| {
        let want = format!("Price: {sentence}");
        assert_eq!(rule.problem(text, "Price"), Some(want), "{text}");
    };
    said("250", percent(Grid::Any), "Write a number from 0 to 100.");
    said("-1", percent(Grid::Any), "Write a number from 0 to 100.");
    said(
        "4-2",
        any(None, None),
        "Write a number, for example 12 or 12.5.",
    );
    said(
        "4",
        any(Some("5"), None),
        "Write a number, for example 12 or 12.5. It must be 5 or more.",
    );
    said(
        "6",
        any(None, Some("5")),
        "Write a number, for example 12 or 12.5. It must be 5 or less.",
    );
    said(
        "12.5",
        rule(None, None, Grid::Whole),
        "Write a whole number, for example 12.",
    );
    said(
        "12.5",
        percent(Grid::Whole),
        "Write a whole number from 0 to 100.",
    );
    said(
        "42",
        percent(fives()),
        "Write a number from 0 to 100, in steps of 5.",
    );
    said(
        "7.4",
        percent(Grid::Steps("1".into())),
        "Write a whole number from 0 to 100.",
    );
    said(
        "2",
        rule(Some("0.5"), Some("9.5"), Grid::Steps("1".into())),
        "Write a number from 0.5 to 9.5, in steps of 1.",
    );
}

#[test]
fn arrows_step_and_page_keys_take_ten_steps() {
    let key = |k, step| percent(Grid::Any).key_value("5", k, step);
    assert_eq!(key("ArrowUp", "1").as_deref(), Some("6"));
    assert_eq!(key("ArrowDown", "1").as_deref(), Some("4"));
    assert_eq!(key("PageUp", "1").as_deref(), Some("15"));
    assert_eq!(key("PageDown", "1").as_deref(), Some("0"));
    assert_eq!(key("ArrowUp", "0.5").as_deref(), Some("5.5"));
}

#[test]
fn a_decimal_steps_exactly_with_the_arrows() {
    let open = NumberRule::default();
    let up = open.key_value("19.99", "ArrowUp", "1");
    assert_eq!(up.as_deref(), Some("20.99"));
    let down = open.key_value("20.99", "ArrowDown", "1");
    assert_eq!(down.as_deref(), Some("19.99"));
}

// The closest test is `a_decimal_steps_exactly_with_the_arrows`; there every number is a value, and here the arrows leave a number that
// is not one.
#[test]
fn an_arrow_takes_a_number_between_two_values_to_the_next_one() {
    let go = |grid, v, n| percent(grid).stepped(v, n, "5");
    assert_eq!(go(fives(), "42", 1), "45");
    assert_eq!(go(fives(), "42", -1), "40");
    assert_eq!(go(fives(), "42", 2), "50");
    assert_eq!(go(fives(), "40", 1), "45");
    let whole = |v, n, step| rule(None, None, Grid::Whole).stepped(v, n, step);
    assert_eq!(whole("12.5", 1, "1"), "13");
    assert_eq!(whole("12.5", -1, "1"), "12");
    assert_eq!(whole("-2.5", 1, "1"), "-2");
    assert_eq!(whole("-2.5", -1, "1"), "-3");
    assert_eq!(
        whole("3", 1, "0.5"),
        "4",
        "a whole number moves by whole steps"
    );
    assert_eq!(whole("3", 1, "2"), "5");
    assert_eq!(whole("x", 1, "1"), "1");
}

#[test]
fn home_and_end_go_to_the_limits_when_there_are_some() {
    let key = |k, rule: NumberRule| rule.key_value("5", k, "1");
    assert_eq!(key("Home", percent(Grid::Any)).as_deref(), Some("0"));
    assert_eq!(key("End", percent(Grid::Any)).as_deref(), Some("100"));
    assert_eq!(key("Home", NumberRule::default()), None);
    assert_eq!(key("x", NumberRule::default()), None);
}

#[test]
fn an_empty_field_starts_from_the_minimum_or_zero() {
    let up = |v, rule: NumberRule| rule.key_value(v, "ArrowUp", "1");
    let from_ten = rule(Some("10"), None, Grid::Any);
    assert_eq!(up("", from_ten).as_deref(), Some("11"));
    assert_eq!(up("", NumberRule::default()).as_deref(), Some("1"));
    assert_eq!(up("100", percent(Grid::Any)).as_deref(), Some("100"));
}

// The closest test is `a_number_between_two_values_is_wrong_and_never_moved_to_one` (it sets up the same 0 to 9.5 whole-number rule); it
// judges typed text, and this one is about what the keys and the stepper produce.
#[test]
fn whole_numbers_with_fractional_limits_step_inside_the_whole_numbers_between() {
    let r = rule(Some("0.5"), Some("9.5"), Grid::Whole);
    let keys = |v, k| r.key_value(v, k, "1").unwrap_or_default();
    let all = [
        ("9", "ArrowUp"),
        ("1", "ArrowDown"),
        ("5", "End"),
        ("5", "Home"),
        ("5", "PageUp"),
        ("5", "PageDown"),
    ];
    let got: Vec<String> = all.iter().map(|(v, k)| keys(v, k)).collect();
    assert_eq!(got, ["9", "1", "9", "1", "9", "1"]);
    for v in &got {
        assert!(r.takes(v), "{v} is taken");
    }
    assert_eq!(r.stepped("0", 1, "1"), "1", "from outside the limits");
    let negative = rule(Some("-9.5"), Some("-0.5"), Grid::Whole);
    assert_eq!(negative.key_value("-5", "Home", "1").as_deref(), Some("-9"));
    assert_eq!(negative.key_value("-5", "End", "1").as_deref(), Some("-1"));
}

// The closest test is `whole_numbers_with_fractional_limits_step_inside_the_whole_numbers_between` (same 0.5 to 9.5 rule); this one is about
// what the rule says and about limits that hold no whole number.
#[test]
fn the_message_names_the_whole_numbers_the_keys_use() {
    let r = rule(Some("0.5"), Some("9.5"), Grid::Whole);
    assert_eq!(r.limits(), (Some("1".into()), Some("9".into())));
    assert!(r.expected().contains('9') && !r.expected().contains("9.5"));
    assert!(!r.expected().contains("0.5"), "{}", r.expected());
    let none = rule(Some("0.2"), Some("0.8"), Grid::Whole);
    for k in ["Home", "End", "ArrowUp", "ArrowDown", "PageUp", "PageDown"] {
        let got = none.key_value("0", k, "1").unwrap_or_else(|| "0".into());
        assert_eq!(got, "0", "{k} leaves the value");
    }
    assert_eq!(none.stepped("5", 1, "1"), "5");
    assert!(!none.takes("0") && !none.takes("1"));
}
