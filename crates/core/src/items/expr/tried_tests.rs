//! Tests of the samples a formula with json fields is tried with (issues #1336 and #1828), through `Expression::check`.
//!
//! Closest test: `check_refuses_an_unknown_field_and_a_type_error` in `expr_tests.rs`. It cannot be extended: it is at the size limit of
//! a function.

use super::{Expression, Kind};
use std::collections::BTreeMap;

const NUMBER: Option<Kind> = Some(Kind::Number);
const TEXT: Option<Kind> = Some(Kind::Text);
const YES: Option<Kind> = Some(Kind::Bool);

/// The kinds the formula can give. `s` and `name` are json fields, `a` holds a number and `j` is a link.
fn check(src: &str) -> Result<Vec<Option<Kind>>, String> {
    let known = [
        ("a", Kind::Number),
        ("j", Kind::Any),
        ("name", Kind::Json),
        ("s", Kind::Json),
    ];
    let known: BTreeMap<String, Kind> = known.map(|(k, v)| (k.to_string(), v)).into();
    Expression::parse(src)
        .and_then(|e| e.check(&known))
        .map_err(|e| e.to_string())
}

#[test]
fn a_json_field_gives_the_kind_of_every_sample_that_works() {
    assert_eq!(check("max(s)"), Ok(vec![NUMBER; 6]));
    let any = [
        vec![NUMBER; 5],
        vec![TEXT; 2],
        vec![YES; 2],
        vec![TEXT; 2],
        vec![None; 5],
    ];
    assert_eq!(check("s"), Ok(any.concat()));
    assert_eq!(check("s[7]"), Ok(vec![None]));
    assert!(check("upper(a) + s").is_err());
    // The samples that fail say nothing of another kind here: `upper(a)` fails whatever `s` holds.
    assert_eq!(check("s == true ? 0 : upper(a)"), Ok(vec![NUMBER]));
}

#[test]
fn a_member_of_a_json_list_can_be_of_every_kind() {
    assert_eq!(check("s[0]"), Ok(vec![NUMBER, TEXT, YES, TEXT]));
    assert_eq!(check("upper(s[0])"), Ok(vec![TEXT; 2]));
    let days = "s == true ? 'x' : days_between(s[0], s[1])";
    assert_eq!(check(days), Ok(vec![TEXT, NUMBER]));
}

#[test]
fn a_sample_that_fails_beside_an_empty_link_leaves_the_kind_open() {
    assert_eq!(check("upper(a) + s + j"), Ok(vec![None]));
    // Some samples work and others fail on the empty link: with the link set, the formula can give another kind.
    assert_eq!(check("s == true ? 0 : upper(j)"), Ok(vec![NUMBER, None]));
    assert_eq!(check("s == j"), Ok(vec![YES; 16]));
}

#[test]
fn a_sample_that_fails_with_two_json_fields_leaves_the_kind_open() {
    // Both fields get the same sample, but `s` can hold yes while `name` holds a text.
    let given = check("s ? upper(name) : 0");
    assert_eq!(given, Ok(vec![NUMBER, None, TEXT]));
    assert_eq!(check("max(s) + size(upper(name))"), Ok(vec![None]));
    // When every sample works, nothing is open.
    assert_eq!(check("s == name"), Ok(vec![YES; 16]));
}

#[test]
fn every_branch_a_json_field_picks_counts_when_no_sample_takes_it() {
    // Both fields always get the same sample, so none fails and none takes the other branch.
    assert_eq!(
        check("s == name ? 0 : 'x'"),
        Ok([vec![NUMBER; 16], vec![TEXT]].concat())
    );
    let open = check("s == true ? name : 0").unwrap_or_default();
    assert!(open.contains(&TEXT) && open.contains(&None), "{open:?}");
    // The other branch reads one of the two fields, so a sample that fails there opens nothing.
    let one_field = check("s == name ? 0 : upper(s)");
    assert_eq!(one_field, Ok([vec![NUMBER; 16], vec![TEXT]].concat()));
    // Two members of one list are never samples of two kinds.
    let members = "s[0] == true ? upper(s[1]) : 0";
    assert_eq!(check(members), Ok(vec![NUMBER, NUMBER, NUMBER, TEXT]));
    let two_kinds = "s[0] == true ? concat(upper(s[1]), round(s[2])) : 0";
    assert_eq!(check(two_kinds), Ok(vec![NUMBER, NUMBER, NUMBER, None]));
    // One value of the right kind is not the right value.
    assert_eq!(
        check("s == 'draft' ? 'x' : 0"),
        Ok([vec![NUMBER; 16], vec![TEXT]].concat())
    );
    // Branches inside a branch, inside an argument, and in a condition, which gives nothing itself.
    let nested = "s == 'p' ? 1 : (s == 'q' ? true : 'x')";
    assert_eq!(
        check(nested),
        Ok([vec![TEXT; 16], vec![NUMBER, YES]].concat())
    );
    let argument = "coalesce(if(s == name, 1, 'x'), 2)";
    assert_eq!(check(argument), Ok([vec![NUMBER; 16], vec![TEXT]].concat()));
    let condition = "(s == 'p' ? 'y' : 'z') == 'y' ? 1 : 2";
    assert_eq!(check(condition), Ok(vec![NUMBER; 16]));
}

#[test]
fn every_value_of_a_written_list_or_map_that_a_json_field_picks_counts() {
    assert_eq!(check("[0, 'x'][s[0]]"), Ok(vec![TEXT, NUMBER]));
    assert_eq!(check("{'a': 1, 'b': 'x'}[s]"), Ok(vec![NUMBER, TEXT]));
    // A list beside a json field is not one it picks from.
    assert_eq!(check("[0, 'x'] == s"), Ok(vec![YES; 16]));
    // The keys give nothing.
    assert_eq!(check("{'a': 1, 'b': 2}[s]"), Ok(vec![NUMBER]));
}

#[test]
fn only_a_json_field_opens_a_branch_no_sample_takes() {
    assert_eq!(check("a == 5 ? 'x' : 0"), Ok(vec![NUMBER]));
    assert_eq!(check("a == 5 ? 'x' : max(s)"), Ok(vec![NUMBER; 6]));
    // Both branches give the same kind.
    assert_eq!(check("s == name ? 1 : 0"), Ok(vec![NUMBER; 16]));
}

#[test]
fn a_formula_with_too_many_ways_through_it_leaves_the_kind_open() {
    let sum = |choices: usize| vec!["(s == 'p' ? 1 : 2)"; choices].join(" + ");
    // Four choices are 16 ways, five are 32.
    assert_eq!(check(&sum(4)), Ok(vec![NUMBER; 16]));
    assert_eq!(check(&sum(5)), Ok([vec![NUMBER; 16], vec![None]].concat()));
    // A choice in the last branch of another adds one way.
    let chain = |choices: usize| format!("{}2", "s ? 1 : ".repeat(choices));
    assert_eq!(check(&chain(15)), Ok(vec![NUMBER; 2]));
    assert_eq!(check(&chain(16)), Ok(vec![NUMBER, NUMBER, None]));
}
