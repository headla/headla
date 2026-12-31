//! The merge gate's mutation testing (`.github/scripts/merge_gate.py`, issue #521) run for real with the
//! pinned cargo-mutants on planted repositories: a test that asserts nothing leaves a surviving mutant and
//! fails the gate with its file, line and change; a test that checks the answer passes it; a new file that is
//! not committed yet is mutated too, and so is a file renamed and edited; a change without product code is
//! not mutated; a stage that cannot run fails the gate with a report line, a full run starts from an empty
//! output folder, and a relative `--out` is the caller's folder. The mutants run on a scratch copy (issue
//! #566): a gate killed part-way leaves every file of the tree as it was, a second run fails while a gate
//! lives and runs once it is gone (even while a process a test started still runs; that run stops it, issue
//! #726), and a file that still holds a cargo-mutants change fails the gate.
//!
//! Closest test: `parallel_merges.rs` (builds a temporary repository with branches). It cannot be extended:
//! it holds the change log and step registry rules, and these cases build and mutate a crate of their own.

mod merge_gate_helpers;

use merge_gate_helpers::{
    commit, gate_at, gate_in, gate_started, gone, planted, run, tools, tree, write, Scratch,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const DOUBLE: &str = "//! planted\n/// Twice n.\npub fn double(n: i32) -> i32 {\n    n * 2\n}\n";
const ASSERTS_NOTHING: &str = "#[test]\nfn doubles() {\n    let _ = planted::double(3);\n}\n";
const CHECKS: &str = "#[test]\nfn doubles() {\n    assert_eq!(planted::double(3), 6);\n}\n";

/// A planted crate whose change adds `double` and the test `test`.
fn changed(name: &str, test: &str) -> Scratch {
    tools();
    let dir = planted(name, &[("src/lib.rs", "//! planted\n")]);
    let change = [("src/lib.rs", DOUBLE), ("tests/double.rs", test)];
    commit(&dir, &change, "feat: double");
    dir
}

#[test]
fn a_planted_test_that_asserts_nothing_fails_the_gate_through_a_surviving_mutant() {
    let dir = changed("asserts-nothing", ASSERTS_NOTHING);
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("survived (no test failed): src/lib.rs:4:7: replace"),
        "{said}"
    );
    assert!(
        said.contains("**FAILED** Mutation testing") && said.contains("MERGE_GATE_FAILED"),
        "{said}"
    );
}

#[test]
fn a_test_that_checks_the_answer_catches_every_mutant_and_passes_the_gate() {
    let dir = changed("checks", CHECKS);
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains(", 0 survived"), "{said}");
    assert!(
        said.contains("**passed** Mutation testing") && said.contains("MERGE_GATE_OK"),
        "{said}"
    );
    // The mutants run in place: every changed file is the branch's own again afterwards.
    let lib = fs::read_to_string(dir.join("src/lib.rs")).unwrap_or_default();
    assert_eq!(lib, DOUBLE);
}

#[test]
fn a_new_file_that_is_not_committed_yet_is_mutated_too() {
    let dir = changed("untracked", CHECKS);
    let lib = format!("{DOUBLE}pub mod twice;\n");
    let twice = DOUBLE.replace("double", "twice");
    write(&dir, &[("src/lib.rs", &lib), ("src/twice.rs", &twice)]);
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("src/twice.rs:4:7: replace"), "{said}");
}

const OLD: &str = "//! planted\n/// Twice n.\npub fn double(n: i32) -> i32 {\n    n * 2\n}\n/// Three times n.\npub fn triple(n: i32) -> i32 {\n    n * 3\n}\n";
const BOTH: &str = "#[test]\nfn both() {\n    assert_eq!(planted::twice::double(3), 6);\n    assert_eq!(planted::twice::triple(3), 9);\n}\n";

// Closest test: `a_new_file_that_is_not_committed_yet_is_mutated_too`. It cannot be extended: its new file
// is untracked and takes another diff path, while a rename needs a base that already holds the old file.
#[test]
fn a_file_renamed_and_edited_is_mutated_as_a_whole_new_file() {
    tools();
    let lib = "//! planted\npub mod old;\n";
    let dir = planted("renamed", &[("src/lib.rs", lib), ("src/old.rs", OLD)]);
    assert!(fs::remove_file(dir.join("src/old.rs")).is_ok());
    let twice = OLD.replace("n * 3", "n + n + n");
    let change = [
        ("src/lib.rs", "//! planted\npub mod twice;\n"),
        ("src/twice.rs", twice.as_str()),
        ("tests/both.rs", BOTH),
    ];
    commit(&dir, &change, "refactor: rename old to twice");
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 0, "{said}");
    let diff = fs::read_to_string(dir.join("out/mutants/change.diff")).unwrap_or_default();
    assert!(!diff.contains("rename from"), "{diff}");
    assert!(diff.contains("+++ b/src/twice.rs"), "{diff}");
}

/// What cargo-mutants writes into a mutated line; built from two parts, so no file of Headla holds it whole.
const MARKER: &str = concat!("/* ~ changed by ", "cargo-mutants ~ */");

#[test]
fn a_change_without_product_code_is_not_mutated_and_a_file_left_mutated_fails_the_gate() {
    tools();
    let dir = planted("tests-only", &[("src/lib.rs", DOUBLE)]);
    commit(&dir, &[("tests/double.rs", CHECKS)], "test: double");
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("no product Rust code changed"), "{said}");
    // A tracked file that still holds a mutant from a broken run fails the gate, before anything is mutated.
    let left = DOUBLE.replace("n * 2", &format!("n {MARKER} + 2"));
    write(&dir, &[("src/lib.rs", &left)]);
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("**FAILED** Mutation testing")
            && said.contains("src/lib.rs still holds a change of cargo-mutants"),
        "{said}"
    );
}

/// A listed file of the tree with its bytes; none when it is deleted (see [`tree`]).
type File = (String, Option<Vec<u8>>);

/// The files of `after` that are new, deleted or differ from `before`, with their text.
fn changes(before: &[File], after: &[File]) -> Vec<String> {
    let changed = after.iter().filter(|file| !before.contains(file));
    let shown = |(path, bytes): &File| match bytes {
        Some(bytes) => format!("{path}:\n{}", String::from_utf8_lossy(bytes)),
        None => format!("{path}: deleted"),
    };
    changed.map(shown).collect()
}

/// A test that checks the answer. On the first mutant it starts a stand-in in a process group of its own, as a
/// test that starts a server does: neither a cargo-mutants that ends nor its timeout stops it. The stand-in
/// writes its process id to `ready` and lives while `hold` is there; the test waits as long, so that run of
/// cargo-mutants stays part-way. Later mutants (`ready` is there) are checked at once.
const CHECKS_HOLDING: &str = r###"use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn doubles() {
    let got = planted::double(3);
    if got != 6 && !Path::new("READY").exists() {
        let wait = r##"echo $$ > "$1.new"; mv "$1.new" "$1"; while [ -e "$2" ]; do sleep 0.1; done"##;
        let mut stand_in = Command::new("sh");
        stand_in.args(["-c", wait, "sh", "READY", "HOLD"]).process_group(0);
        let _ = stand_in.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        while Path::new("HOLD").exists() {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    assert_eq!(got, 6);
}
"###;

/// [`CHECKS_HOLDING`] with its two files.
fn checks_holding(ready: &Path, hold: &Path) -> String {
    let quoted = |path: &Path| format!("{:?}", path.display().to_string());
    let fixture = CHECKS_HOLDING.replace("\"READY\"", &quoted(ready));
    fixture.replace("\"HOLD\"", &quoted(hold))
}

/// Run the gate's mutants stage on `dir` with its results in `out/<name>`, beside a run that writes to `out`.
fn second_gate(dir: &Path, name: &str) -> (i32, String) {
    let out = dir.join("out").join(name).display().to_string();
    gate_at(dir, dir, &["mutants", "--base", "main", "--out", &out])
}

/// The planted files of the gate's scratch copy in `dir/target` (`merge-gate-tree-*`), with their text; empty
/// when there is no copy.
fn scratch_files(dir: &Path) -> Vec<(String, String)> {
    let entries = fs::read_dir(dir.join("target")).into_iter().flatten();
    let copies = entries.flatten().map(|e| e.path()).filter(|p| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        p.is_dir() && name.starts_with("merge-gate-tree-")
    });
    let read = |base: &Path, p: &str| fs::read_to_string(base.join(p)).unwrap_or_default();
    let files = ["src/lib.rs", "tests/double.rs"];
    let each = |base: PathBuf| files.map(|p| (p.to_string(), read(&base, p)));
    copies.flat_map(each).collect()
}

/// A second run while the gate `first` lives is refused, says why, and leaves the first run's scratch copy as
/// it was: cargo-mutants of the first run still works in it.
fn second_gate_is_refused(dir: &Path, first: u32) {
    let copy = scratch_files(dir);
    assert_eq!(copy.len(), 2, "the first run has no scratch copy");
    let (code, said) = second_gate(dir, "second");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("another merge gate run") && said.contains(&first.to_string()),
        "{said}"
    );
    assert_eq!(scratch_files(dir), copy, "the refused run changed the copy");
}

/// Whether the process `pid` still runs.
fn alive(dir: &Path, pid: &str) -> bool {
    run(dir, "kill", &["-0", pid], &[]).0 == 0
}

// Closest test: `a_test_that_checks_the_answer_catches_every_mutant_and_passes_the_gate` (it checks the
// branch's file after a run). It cannot be extended: it needs a finished run for its figures, while this one
// stops the gate part-way, as a closed connection to the build machine did on 9 Dec (issue #566).
#[test]
fn a_gate_killed_while_a_mutant_runs_leaves_the_tree_unchanged_and_never_blocks_the_next_run() {
    tools();
    let dir = planted("killed", &[("src/lib.rs", "//! planted\n")]);
    // Both files lie in the ignored target folder, so they are not part of the tree; the scratch folder takes
    // `hold` with it when an assertion fails, so no stand-in outlives the test.
    let (ready, hold) = (dir.join("target/ready"), dir.join("target/hold"));
    write(&dir, &[("target/hold", "")]);
    let test = checks_holding(&ready, &hold);
    let change = [("src/lib.rs", DOUBLE), ("tests/double.rs", test.as_str())];
    commit(&dir, &change, "feat: double");
    let before = tree(&dir);
    let mut gate = gate_started(&dir, "mutants", "main");
    let deadline = Instant::now() + Duration::from_secs(600);
    while !ready.exists() {
        let ended = gate.try_wait().ok().flatten();
        assert!(
            ended.is_none() && Instant::now() < deadline,
            "no mutant started: {ended:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    second_gate_is_refused(&dir, gate.id());
    // Only the gate's own process dies: its cargo-mutants and the stand-in a test started still run.
    let (code, said) = run(&dir, "kill", &["-s", "KILL", &gate.id().to_string()], &[]);
    assert_eq!(code, 0, "{said}");
    let _ = gate.wait();
    assert_eq!(changes(&before, &tree(&dir)), Vec::<String>::new());
    assert_eq!(tree(&dir), before, "a file of the tree was removed");
    // The lock ended with the gate: the next run runs at once, though the stand-in still lives.
    let stand_in = fs::read_to_string(&ready)
        .unwrap_or_default()
        .trim()
        .to_string();
    assert!(alive(&dir, &stand_in), "the stand-in {stand_in:?} is gone");
    let (code, said) = second_gate(&dir, "third");
    assert_eq!(code, 0, "{said}");
    // That run stopped the killed run's whole session first, the stand-in too (issue #726).
    assert!(gone(&stand_in), "the stand-in {stand_in:?} still runs");
    assert_eq!(tree(&dir), before, "the next run changed the tree");
}

#[test]
fn a_stage_that_cannot_run_fails_the_gate_and_a_full_run_clears_old_figures() {
    let dir = planted("no-base", &[("src/lib.rs", DOUBLE)]);
    // Run from a subfolder with a relative `--out`: the results go under that subfolder, not the root.
    let stale = dir.join("src/out/mutants/cargo-mutants.log");
    write(
        &dir,
        &[
            ("src/out/mutants/cargo-mutants.log", "old"),
            ("src/out/report.md", "old"),
        ],
    );
    let args = ["all", "--base", "no-such-base", "--out", "out"];
    let (code, said) = gate_at(&dir, &dir.join("src"), &args);
    assert_eq!(code, 1, "{said}");
    assert!(!stale.exists(), "an old run's output was kept: {said}");
    assert!(
        said.contains("**FAILED** Mutation testing: could not run")
            && said.contains("no-such-base"),
        "{said}"
    );
    // Every stage of the registry runs in `all`: the baselines check of issue #629 too.
    assert!(
        said.contains("**FAILED** Baselines: could not run"),
        "{said}"
    );
    assert!(!said.contains("Traceback"), "{said}");
    let report = fs::read_to_string(dir.join("src/out/report.md")).unwrap_or_default();
    assert!(report.contains("no-such-base"), "{report}");
}
