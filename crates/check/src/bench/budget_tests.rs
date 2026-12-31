//! The budgets (issue #126): a run that is more than 10 % over a budget fails, and nothing else does by accident.

use super::*;

fn number(id: &str, value: f64) -> Measured {
    Measured {
        id: id.into(),
        label: id.into(),
        unit: "ms",
        value,
    }
}

fn budgets(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

#[test]
fn a_run_more_than_ten_percent_over_a_budget_fails() {
    let b = budgets(&[("list_p95_ms", 100.0)]);
    for (value, fails) in [
        (60.0, false),
        (100.0, false),
        (105.0, false),
        (110.0, false),
        (110.1, true),
        (250.0, true),
    ] {
        let lines = judge(&b, &[number("list_p95_ms", value)]);
        assert_eq!(failed(&lines), fails, "{value} against 100");
    }
}

#[test]
fn between_the_budget_and_the_margin_it_passes_with_the_percentage_over() {
    let lines = judge(&budgets(&[("a", 100.0)]), &[number("a", 105.0)]);
    match &lines[0].verdict {
        Verdict::Close(p) => assert!((p - 5.0).abs() < 1e-9, "{p}"),
        other => panic!("{other:?}"),
    }
    assert!(!failed(&lines));
    assert_eq!(
        judge(&budgets(&[("a", 100.0)]), &[number("a", 40.0)])[0].verdict,
        Verdict::Within
    );
    assert!(
        matches!(judge(&budgets(&[("a", 100.0)]), &[number("a", 200.0)])[0].verdict, Verdict::Over(p) if (p - 100.0).abs() < 1e-9)
    );
}

#[test]
fn a_number_without_a_budget_is_reported_and_not_judged() {
    let lines = judge(
        &budgets(&[("a", 1.0)]),
        &[number("a", 1.0), number("free", 9999.0)],
    );
    assert_eq!(lines[1].verdict, Verdict::Free);
    assert_eq!(lines[1].budget, None);
    assert!(!failed(&lines));
}

#[test]
fn a_budget_for_a_number_that_was_not_measured_fails_the_run() {
    let lines = judge(&budgets(&[("a", 1.0), ("gone", 5.0)]), &[number("a", 1.0)]);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1].verdict, Verdict::NotMeasured);
    assert_eq!(lines[1].value, None);
    assert!(failed(&lines), "a budget that means nothing is a failure");
}

#[test]
fn the_budget_file_is_read_and_a_bad_one_says_what_is_wrong() {
    let ok = parse(r#"{"budgets": {"idle_rss_mb": 150, "list_p95_ms": 40.5}}"#).unwrap();
    assert_eq!(ok["idle_rss_mb"], 150.0);
    assert_eq!(ok["list_p95_ms"], 40.5);
    for (bad, word) in [
        ("not json", "not JSON"),
        (r#"{"limits": {}}"#, "\"budgets\""),
        (r#"{"budgets": {}}"#, "no budget"),
        (r#"{"budgets": {"a": 0}}"#, "positive"),
        (r#"{"budgets": {"a": -3}}"#, "positive"),
        (r#"{"budgets": {"a": "fast"}}"#, "positive"),
        (r#"{"budgets": {"list_rps": 100}}"#, "throughput"),
    ] {
        let e = parse(bad).unwrap_err();
        assert!(e.contains(word), "{bad}: {e}");
    }
}
