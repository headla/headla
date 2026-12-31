//! The merge gate's baselines stage (`.github/scripts/merge_gate_stages/baselines.py`, issue #629) on planted
//! repositories: a branch that adds a line to a baseline in `crates/arch/baselines/`, raises an entry's
//! `, <n> times` count or the duplication `total: <n> lines`, or adds a new baseline file fails the gate with
//! the file and line; a removed line and a lower figure pass. Each check compares the code with the baseline
//! of its own tree, so only this stage holds a baseline to the copy at the merge base. A key held more than once
//! is compared line by line, and git's messages on stderr never count as lines of the base (issue #725); a removed
//! earlier line of such a key is no rise (issue #775).
//!
//! Closest test: `merge_gate_planted.rs` (runs the gate on planted repositories with the same helpers). It
//! cannot be extended: it is near the 300-line limit, and it holds the mutation testing stage, which builds
//! and mutates a crate, while these cases only compare text files.

mod merge_gate_helpers;

use merge_gate_helpers::{commit, gate_in, planted, run, Scratch};
use std::fs;
use std::path::{Path, PathBuf};

const DUPLICATION: &str = "crates/arch/baselines/duplication.txt";
const LAYERS: &str = "crates/arch/baselines/layers.txt";
const BASE_DUPLICATION: &str =
    "# The copies.\na.rs: block 1, 2 times\nb.rs: block 2\ntotal: 10 lines\n";
const BASE_LAYERS: &str = "# Components that import upwards.\nw.rs: crate::app\n";

/// A planted repository whose `main` holds the two baselines above, with `changes` committed on the branch.
fn branch(name: &str, changes: &[(&str, &str)]) -> Scratch {
    let base = [(DUPLICATION, BASE_DUPLICATION), (LAYERS, BASE_LAYERS)];
    let dir = planted(name, &base);
    commit(&dir, changes, "chore: change the baselines");
    dir
}

/// Run the baselines stage on `dir` against `main`; it must fail, and what it said must hold every one of `says`.
fn fails_naming(dir: &Scratch, says: &[&str]) {
    let (code, said) = gate_in(dir, "baselines", "main");
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("**FAILED** Baselines"), "{said}");
    for words in says {
        assert!(said.contains(words), "missing {words:?} in:\n{said}");
    }
}

#[test]
fn a_new_baseline_line_fails_the_gate() {
    let layers = format!("{BASE_LAYERS}x.rs: crate::app\n");
    let dir = branch("new-line", &[(LAYERS, &layers)]);
    fails_naming(&dir, &[&format!("{LAYERS}:3: new line `x.rs: crate::app`")]);
}

#[test]
fn a_raised_duplication_total_fails_the_gate() {
    let raised = BASE_DUPLICATION.replace("total: 10 lines", "total: 12 lines");
    let dir = branch("total", &[(DUPLICATION, &raised)]);
    fails_naming(
        &dir,
        &[&format!(
            "{DUPLICATION}:4: the total rose from 10 to 12 lines"
        )],
    );
}

#[test]
fn a_raised_times_count_fails_the_gate() {
    let raised = BASE_DUPLICATION.replace(", 2 times", ", 3 times");
    let dir = branch("times", &[(DUPLICATION, &raised)]);
    let line = format!("{DUPLICATION}:2: `a.rs: block 1` rose from 2 to 3 times");
    fails_naming(&dir, &[&line]);
}

#[test]
fn a_new_baseline_file_fails_the_gate() {
    let rule = "crates/arch/baselines/rule.txt";
    let dir = branch("new-file", &[(rule, "# A new rule.\nz.rs: offender\n")]);
    fails_naming(&dir, &[&format!("{rule}:2: new line `z.rs: offender`")]);
}

#[test]
fn a_new_total_line_on_a_file_whose_base_has_none_fails_the_gate() {
    let layers = format!("{BASE_LAYERS}total: 3 lines\n");
    let dir = branch("new-total", &[(LAYERS, &layers)]);
    fails_naming(&dir, &[&format!("{LAYERS}:3: new line `total: 3 lines`")]);
}

#[test]
fn a_repeated_key_is_compared_line_by_line() {
    // Issue #725: the base holds one key twice, 2 and then 5 times. Raising the first to 3 stays below the
    // last figure, so only a comparison by position finds it.
    let repeated = |first: u32| format!("c.rs: block 3, {first} times\nc.rs: block 3, 5 times\n");
    let dir = planted("repeated", &[(DUPLICATION, &repeated(2))]);
    commit(
        &dir,
        &[(DUPLICATION, &repeated(3))],
        "chore: raise the first",
    );
    let (code, said) = gate_in(&dir, "baselines", "main");
    assert_eq!(code, 1, "{said}");
    let line = format!("{DUPLICATION}:1: `c.rs: block 3` rose from 2 to 3 times");
    assert!(said.contains(&line), "{said}");
    assert!(
        !said.contains(":2: "),
        "the unchanged second line was named: {said}"
    );
    // Issue #775: removing the earlier line keeps the 5, which the base also holds, so nothing rose.
    let kept = "c.rs: block 3, 5 times\n";
    commit(&dir, &[(DUPLICATION, kept)], "chore: remove the first");
    let (code, said) = gate_in(&dir, "baselines", "main");
    assert_eq!(code, 0, "a removed earlier line is no rise: {said}");
    // The kept line still may not rise above every figure the base held for the key.
    let raised = "c.rs: block 3, 6 times\n";
    commit(&dir, &[(DUPLICATION, raised)], "chore: raise the kept line");
    let line = format!("{DUPLICATION}:1: `c.rs: block 3` rose from 5 to 6 times");
    fails_naming(&dir, &[&line]);
}

/// A folder holding a `git` that prints `line` to stderr on `git show` and then runs the real git (issue #775).
fn git_saying_on_show(dir: &Scratch, line: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var("PATH").unwrap_or_default();
    let real = std::env::split_paths(&path)
        .map(|d| d.join("git"))
        .find(|g| g.is_file())
        .unwrap_or_else(|| PathBuf::from("/usr/bin/git"));
    let bin = dir.join("bin");
    let wrapper = format!(
        "#!/bin/sh\nif [ \"$1\" = show ]; then echo '{line}' >&2; fi\nexec '{}' \"$@\"\n",
        real.display()
    );
    assert!(fs::create_dir_all(&bin).is_ok());
    assert!(fs::write(bin.join("git"), wrapper).is_ok());
    let executable = fs::Permissions::from_mode(0o755);
    assert!(fs::set_permissions(bin.join("git"), executable).is_ok());
    let joined = std::env::join_paths(
        [bin.clone()]
            .into_iter()
            .chain(std::env::split_paths(&path)),
    );
    PathBuf::from(joined.unwrap_or_default())
}

#[test]
fn git_messages_on_stderr_are_not_read_as_baseline_lines() {
    // Issue #725: with GIT_TRACE every git call writes trace lines to stderr. Issue #775: `git show` itself also
    // prints the branch's new line to stderr, so a gate that read stderr as the base copy would hold that line
    // as old and miss it. The gate reads only stdout, so it names exactly the one new line.
    let layers = format!("{BASE_LAYERS}x.rs: crate::app\n");
    let dir = branch("stderr", &[(LAYERS, &layers)]);
    let script = headla_arch::source_scan::root().join(".github/scripts/merge_gate.py");
    let (script, out) = (
        script.display().to_string(),
        dir.join("out").display().to_string(),
    );
    let args = ["-I", &script, "baselines", "--base", "main", "--out", &out];
    let path = git_saying_on_show(&dir, "x.rs: crate::app");
    let envs = [("GIT_TRACE", Path::new("1")), ("PATH", path.as_path())];
    let (code, said) = run(&dir, "python3", &args, &envs);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains(&format!("{LAYERS}:3: new line `x.rs: crate::app`")),
        "{said}"
    );
    assert!(
        said.contains("2 files compared with the merge base, 1 lines grew"),
        "{said}"
    );
}

#[test]
fn a_shrunk_baseline_passes_the_gate() {
    // A removed line, a lower count and total, and a new comment all pass.
    let shrunk = "# The copies, fewer now.\na.rs: block 1\ntotal: 7 lines\n";
    let dir = branch(
        "shrunk",
        &[(DUPLICATION, shrunk), (LAYERS, "# None left.\n")],
    );
    let (code, said) = gate_in(&dir, "baselines", "main");
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("**passed** Baselines: 2 files compared with the merge base, none grew."),
        "{said}"
    );
    assert!(said.contains("MERGE_GATE_OK"), "{said}");
}

/// The baseline text with `line` added above a new total, and the layers baseline with `line` added (issue #825).
fn with_line(line: &str, total: &str) -> (String, String) {
    let text =
        BASE_DUPLICATION.replace("total: 10 lines", &format!("{line}\ntotal: {total} lines"));
    (text, format!("{BASE_LAYERS}{line}: crate::app\n"))
}

/// Merge the branch `change` into the branch checked out in `dir`; git's exit code and what it said. The merge runs
/// with a global git config that signs every commit through a signer that always fails, so it passes only because
/// the merge, like the `commit` helper, turns signing off (issue #843).
fn merge_change(dir: &Scratch) -> (i32, String) {
    let global = dir.join("signing.gitconfig");
    let signing = "[commit]\n\tgpgsign = true\n[gpg]\n\tprogram = false\n";
    assert!(fs::write(&global, signing).is_ok());
    let id = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let unsigned = ["-c", "commit.gpgsign=false"];
    let args = [&id[..], &unsigned[..], &["merge", "--no-edit", "change"]].concat();
    run(
        dir,
        "git",
        &args,
        &[("GIT_CONFIG_GLOBAL", global.as_path())],
    )
}

/// The merged duplication baseline in `dir` holds both sides' lines and totals, and the arch test then refuses it
/// for its two totals, naming the one to keep (issue #843).
fn keeps_both_sides_and_fails_the_arch_test(dir: &Scratch) {
    let merged = fs::read_to_string(dir.join(DUPLICATION)).unwrap_or_default();
    for line in [
        "c.rs: block 3",
        "d.rs: block 4",
        "total: 9 lines",
        "total: 8 lines",
    ] {
        assert!(merged.contains(line), "both sides are kept: {merged}");
    }
    let err = headla_arch::duplication::check(&[], &merged).unwrap_err();
    let refused = "the baseline holds 2 total lines";
    assert!(
        err.contains(refused) && err.contains("keep only `total: 0 lines`"),
        "{err}"
    );
}

// A new test, named in issue #825: the closest is `a_new_baseline_line_fails_the_gate`, which plants one branch and runs
// the gate on it; this one merges two branches with git and the tree's own `.gitattributes`, which no gate case does.
#[test]
fn two_branches_adding_different_duplication_lines_merge_without_a_conflict_and_keep_both() {
    let attributes =
        std::fs::read_to_string(headla_arch::source_scan::root().join(".gitattributes"))
            .unwrap_or_default();
    let base = [
        (".gitattributes", attributes.as_str()),
        (DUPLICATION, BASE_DUPLICATION),
        (LAYERS, BASE_LAYERS),
    ];
    let dir = planted("union", &base);
    let (ours, ours_layers) = with_line("c.rs: block 3", "9");
    commit(&dir, &[(DUPLICATION, &ours), (LAYERS, &ours_layers)], "one");
    assert_eq!(run(&dir, "git", &["checkout", "-q", "main"], &[]).0, 0);
    let (theirs, _) = with_line("d.rs: block 4", "8");
    commit(&dir, &[(DUPLICATION, &theirs)], "two");
    let (code, said) = merge_change(&dir);
    assert_eq!(
        code, 0,
        "the duplication baseline merges without a conflict: {said}"
    );
    keeps_both_sides_and_fails_the_arch_test(&dir);
    // The other baselines keep the normal merge: the same edit on both sides of one of them conflicts.
    let start = ["checkout", "-q", "-b", "other", "main~2"];
    assert_eq!(run(&dir, "git", &start, &[]).0, 0);
    let (_, theirs_layers) = with_line("e.rs", "0");
    commit(&dir, &[(LAYERS, &theirs_layers)], "three");
    let (code, said) = merge_change(&dir);
    assert_ne!(
        code, 0,
        "a conflict in another baseline still stops the merge: {said}"
    );
    assert!(
        said.contains(&format!("Merge conflict in {LAYERS}")),
        "{said}"
    );
}
