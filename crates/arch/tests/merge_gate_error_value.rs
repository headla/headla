//! The error that `.cargo/mutants.toml` gives cargo-mutants (`error_values`) is read and compiles in Headla's crates (issue
//! #1202). When the error is renamed or the file is lost, every function that answers a type without a default value loses
//! its only mutant that compiles, and nothing else says why.
//!
//! Closest test: `the_mutants_of_a_file_codec_are_listed_and_every_product_file_is_reached` in `merge_gate_on_headla.rs`,
//! which lists mutants of the gate's scratch copy of Headla. It cannot be extended: it builds nothing, and
//! `the_scratch_copy_is_made_from_the_scratch_copy_too` runs it a second time.

mod merge_gate_helpers;

use merge_gate_helpers::{headla_copy_in, hold, run, scratch_at, shared_target, shown};
use std::fs;

const ERROR: &str = "Err(headla_core::ApiError::SetupClosed.into())";
/// A function whose answer has no default value: its file, and how its mutants start.
const FILE: &str = "crates/core/src/users/theme/custom.rs";
const FUNCTION: &str = "replace CustomTheme::parse -> ";

/// The gate's scratch copy of Headla is checked, not tested (`--check`): the question is only what compiles.
#[test]
fn a_function_whose_answer_has_no_default_is_tried_with_an_error_that_compiles() {
    let target = fs::canonicalize(shared_target()).unwrap_or_else(|_| shared_target());
    // The same path on every run, so the next run reuses the build (issue #959). The build has a target of its own: in the
    // shared one the build scripts of the copy would replace the generated module lists of this checkout by lists that name
    // the files of the copy, and its next build would not find them.
    let folder = target.join("merge-gate-headla-error-value");
    let _held = hold(&folder);
    let dir = headla_copy_in(scratch_at(folder.join("repo")));
    let tree = shown(&dir);
    let out = scratch_at(folder.join("out"));
    let to = out.display().to_string();
    let args = [
        "mutants",
        "--in-place",
        "--check",
        "--colors",
        "never",
        "--output",
        &to,
        "--file",
        FILE,
        "--re",
        FUNCTION,
    ];
    let build = folder.join("target");
    let env = [("CARGO_TARGET_DIR", build.as_path())];
    let (code, said) = run(&tree, "cargo", &args, &env);
    assert_eq!(code, 0, "{said}");
    let results = fs::read_to_string(out.join("mutants.out/outcomes.json")).unwrap_or_default();
    let results: serde_json::Value = serde_json::from_str(&results).unwrap_or_default();
    let compiles = |body: &str| {
        let outcomes = results["outcomes"].as_array().into_iter().flatten();
        let of = |name: &str| name.contains(FUNCTION) && name.ends_with(body);
        outcomes
            .filter(|o| o["scenario"]["Mutant"]["name"].as_str().is_some_and(of))
            .map(|o| o["summary"] == "Success")
            .collect::<Vec<bool>>()
    };
    // The function would have no mutant that compiles without the error.
    assert_eq!(compiles(" with Ok(Default::default())"), [false], "{said}");
    assert_eq!(compiles(ERROR), [true], "{said}");
}
