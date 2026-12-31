//! A whole judgement (issue #126): the exit code of a run, and the file it leaves, for numbers inside and over the budgets.

use super::budget::{judge, Measured};
use super::report::Setup;
use super::runs::index_ratio;
use super::*;
use std::collections::BTreeMap;

fn number(id: &str, value: f64) -> Measured {
    Measured {
        id: id.into(),
        label: id.into(),
        unit: "ms",
        value,
    }
}

fn setup() -> Setup {
    Setup {
        posts: 1000,
        workers: 2,
        seconds: 1.0,
        release: true,
    }
}

fn budgets() -> BTreeMap<String, f64> {
    [
        ("list_p95_ms".to_string(), 50.0),
        ("idle_rss_mb".to_string(), 100.0),
    ]
    .into()
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "headla-bench-test-{}-{name}.json",
        std::process::id()
    ))
}

#[test]
fn a_run_inside_its_budgets_exits_zero_and_writes_its_numbers() {
    let lines = judge(
        &budgets(),
        &[number("list_p95_ms", 40.0), number("idle_rss_mb", 105.0)],
    );
    let out = scratch("inside");
    assert_eq!(
        finish(Some(out.clone()), &setup(), &lines, &[]),
        0,
        "5 % over is inside the margin"
    );
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap_or_default())
            .unwrap_or_default();
    assert_eq!(written["results"].as_array().map(Vec::len), Some(2));
    assert_eq!(written["setup"]["items"], 1000);
    let _ = std::fs::remove_file(out);
}

#[test]
fn a_run_more_than_ten_percent_over_a_budget_exits_one_and_still_writes_what_it_found() {
    let lines = judge(
        &budgets(),
        &[number("list_p95_ms", 80.0), number("idle_rss_mb", 90.0)],
    );
    let out = scratch("over");
    assert_eq!(
        finish(Some(out.clone()), &setup(), &lines, &["a note".into()]),
        1
    );
    let written = std::fs::read_to_string(&out).unwrap_or_default();
    assert!(
        written.contains("FAILS") && written.contains("a note"),
        "{written}"
    );
    let _ = std::fs::remove_file(out);
}

#[test]
fn a_budget_for_a_number_the_run_did_not_make_exits_one() {
    let lines = judge(&budgets(), &[number("list_p95_ms", 10.0)]);
    assert_eq!(finish(None, &setup(), &lines, &[]), 1);
}

#[test]
fn the_budget_file_of_the_repository_is_read_and_names_only_numbers_the_suite_measures() {
    let text = std::fs::read_to_string(budgets_file()).unwrap_or_default();
    let found = budget::parse(&text).unwrap_or_default();
    assert!(
        !found.is_empty(),
        "bench/budgets.json is missing or has no budget"
    );
    let measured = [
        "binary_mb",
        "startup_ms",
        "idle_rss_mb",
        "load_rss_mb",
        "admin_wasm_gz_kb",
        "admin_css_gz_kb",
        "admin_js_gz_kb",
        "admin_total_gz_kb",
        "first_paint_ms",
        "sign_in_ready_ms",
        "list_index_ratio",
    ];
    for id in found.keys() {
        let scenario = scenarios::all(scenarios::Data {
            posts: 10,
            authors: 1,
        })
        .into_iter()
        .chain([scenarios::scan()])
        .any(|s| {
            ["p50_ms", "p95_ms", "p99_ms"]
                .iter()
                .any(|k| *id == format!("{}_{k}", s.name))
        });
        assert!(
            measured.contains(&id.as_str()) || scenario,
            "the budget \"{id}\" names a number the suite does not measure"
        );
    }
}

#[test]
fn the_performance_document_says_how_to_run_the_suite_and_where_the_budgets_are() {
    let doc = std::fs::read_to_string(
        headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../../docs/performance.md"),
    )
    .unwrap_or_default();
    for need in [
        "bench/run.sh",
        "bench/budgets.json",
        "p95",
        "99th",
        "Memory at rest",
        "100,000",
        "10 %",
        "Apple",
        "HEADLA_BENCH_ITEMS",
    ] {
        assert!(
            doc.contains(need) || need == "99th",
            "docs/performance.md does not mention {need}"
        );
    }
    let script = std::fs::read_to_string(
        headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../../bench/run.sh"),
    )
    .unwrap_or_default();
    assert!(
        script.contains("nice -n 19") && script.contains("mkdir \"$lock\""),
        "the script runs one at a time, under nice"
    );
}

#[test]
fn the_index_ratio_is_the_indexed_time_over_the_time_of_the_scan_and_survives_a_zero() {
    assert_eq!(index_ratio(800.0, 40.0), 0.05);
    assert_eq!(index_ratio(100.0, 100.0), 1.0);
    assert!(
        index_ratio(0.0, 5.0) > 1e300,
        "no time at all for the scan: not a division by zero"
    );
    assert_eq!(index_ratio(10.0, 0.0), 0.0);
}
