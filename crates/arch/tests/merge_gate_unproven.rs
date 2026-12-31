//! A changed function none of whose mutants compiles fails the merge gate by its name (issue #1149): no test ran against
//! a change of it, so nothing says that its tests check anything. `.github/mutants-unviable.txt` lists the ones that no
//! mutant can be made for, each with a reason. The report gives the share of the mutants that did not compile.
//!
//! Closest test: `a_mutant_listed_as_equivalent_with_a_reason_passes_and_without_one_is_refused` in
//! `merge_gate_verdicts.rs`. It cannot be extended: it reads the list of mutants, and that file is at the 300-line limit.

mod merge_gate_helpers;

use merge_gate_helpers::{commit, gate, gate_in, mutants_out, planted, scratch, tools, write};
use std::path::Path;

const OPEN: &str = "crates/core/src/door.rs:4:5: replace open -> Door with Default::default()";
const OPEN_ANY: &str = "crates/core/src/door.rs:4:5: replace open -> Door with Door::new()";
const SHUT: &str = "crates/core/src/door.rs:9:5: replace shut -> bool with true";
const SHUT_ANY: &str = "crates/core/src/door.rs:9:5: replace shut -> bool with Default::default()";
const NAMED: &str =
    "no mutant compiles, so nothing proves its tests (see .github/mutants-unviable.txt): \
crates/core/src/door.rs:3: open (2 tried)";

/// The verdict on `out` with `listed` as the reviewed list of functions.
fn verdict(dir: &Path, out: &str, listed: &str) -> (i32, String) {
    write(dir, &[("unviable.txt", listed)]);
    let listed = dir.join("unviable.txt").display().to_string();
    gate(&["mutants-verdict", out, "--unviable", &listed])
}

#[test]
fn a_function_with_unviable_mutants_only_is_named_and_one_with_a_caught_mutant_is_not() {
    let dir = scratch("unviable-only");
    let all = [
        ("unviable", OPEN, 3),
        ("unviable", OPEN_ANY, 3),
        ("caught", SHUT, 8),
        ("unviable", SHUT_ANY, 8),
    ];
    let out = mutants_out(&dir, &all);
    let (code, said) = verdict(&dir, &out, "");
    assert_eq!(code, 1, "{said}");
    assert!(said.contains(NAMED) && !said.contains("shut"), "{said}");
    let share = "75 % of the mutants did not compile";
    assert!(said.contains(share), "{said}");
    // `outcomes.json` names the functions: one it leaves out could be such a function, so the gate fails.
    let short = "{\"total_mutants\": 4, \"outcomes\": []}";
    write(&dir, &[("mutants.out/outcomes.json", short)]);
    let (code, said) = verdict(&dir, &out, "");
    assert_eq!(code, 1, "{said}");
    let why = "outcomes.json names the function of 0 mutants, but 4 were tried";
    assert!(said.contains(why), "{said}");
}

#[test]
fn a_function_listed_with_a_reason_passes_and_a_line_excuses_one_function_only() {
    let dir = scratch("unviable-listed");
    let out = mutants_out(&dir, &[("unviable", OPEN, 3), ("unviable", OPEN_ANY, 3)]);
    let entry = "crates/core/src/door.rs: open";
    let reason = "# a door has no default; the test `opens` proves it";
    let (code, said) = verdict(&dir, &out, &format!("# reviewed\n{entry} {reason}\n"));
    assert_eq!(code, 0, "{said}");
    let listed =
        "listed as a function without a mutant that compiles: crates/core/src/door.rs:3: open";
    assert!(said.contains(listed) && !said.contains(NAMED), "{said}");
    let (code, said) = verdict(&dir, &out, &format!("{entry}\n"));
    assert_eq!(code, 1, "{said}");
    let no_reason = "unviable.txt:1 has no reason (write `<file>: <function> # <reason>`)";
    assert!(said.contains(no_reason), "{said}");
    // Two functions of that name: the line has to say which one it means.
    let out = mutants_out(&dir, &[("unviable", OPEN, 3), ("unviable", OPEN_ANY, 30)]);
    let (code, said) = verdict(&dir, &out, &format!("{entry} {reason}\n"));
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("matches 2 functions (at 3:1, 30:1)"),
        "{said}"
    );
    let first = format!("crates/core/src/door.rs:3: open {reason}\n");
    let (code, said) = verdict(&dir, &out, &first);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("door.rs:30: open (1 tried)"), "{said}");
}

const DOOR: &str =
    "//! planted\n/// A door.\n#[derive(Debug, PartialEq)]\npub struct Door(pub u32);\n\
/// The first door.\npub fn first() -> Door {\n    Door(1)\n}\n";
const CHECKS: &str =
    "#[test]\nfn opens() {\n    assert_eq!(planted::first(), planted::Door(1));\n}\n";

// Closest test: the two above. They are not extended: they plant the results, while here cargo-mutants itself says what
// compiles, and the gate reads the list of the repository.
#[test]
fn the_gate_names_a_planted_function_with_unviable_mutants_only_until_the_repository_lists_it() {
    tools();
    let dir = planted("unviable-only", &[("src/lib.rs", "//! planted\n")]);
    commit(
        &dir,
        &[("src/lib.rs", DOOR), ("tests/door.rs", CHECKS)],
        "feat: door",
    );
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 1, "{said}");
    // A function starts at its doc comment.
    assert!(said.contains("src/lib.rs:5: first (1 tried)"), "{said}");
    let list = "src/lib.rs: first # a door has no default; `opens` proves it\n";
    write(&dir, &[(".github/mutants-unviable.txt", list)]);
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("MERGE_GATE_OK"), "{said}");
}
