//! The merge gate's mutation testing in parallel copies (`.github/scripts/merge_gate_jobs.py`, issue #1063): the
//! gate gives the same verdicts with one job and with four; with four, every job builds in a copy, a target folder
//! and a database of its own, and the checkout and the target folder hold nothing of them afterwards. The number of
//! jobs follows the mutants, the cores and the free disk; without room, or without a database per job, the gate runs
//! one job and says so.
//!
//! Closest test: `merge_gate_planted.rs` (the gate on a planted crate). It cannot be extended: it is at 282 of its
//! 300 lines, and these cases need a crate whose mutants are caught, survive and time out in one run.

mod merge_gate_helpers;

use headla_arch::source_scan::root;
use merge_gate_helpers::{commit, planted, run, scratch, tools, tree, write, Scratch};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// `double` is tested, `triple` is called by a test that asserts nothing, and one mutant of `count` never ends.
const LIB: &str = "//! planted
/// Twice n.
pub fn double(n: u32) -> u32 {
    n * 2
}
/// Three times n.
pub fn triple(n: u32) -> u32 {
    n * 3
}
/// Counts to n.
pub fn count(n: u32) -> u32 {
    let mut i = 0;
    while i < n {
        i += 1;
    }
    i
}
";

/// The planted tests; the first writes down where it runs, one line per run, to the file `SEEN`.
const TESTS: &str = r#"use std::io::Write;

#[test]
fn doubles() {
    let var = |name| std::env::var(name).unwrap_or_default();
    let cwd = std::env::current_dir().unwrap();
    let line = format!("{}|{}|{}\n", cwd.display(), var("CARGO_TARGET_DIR"), var("DATABASE_URL"));
    let mut seen = std::fs::OpenOptions::new().create(true).append(true).open("SEEN").unwrap();
    seen.write_all(line.as_bytes()).unwrap();
    assert_eq!(planted::double(3), 6);
}

#[test]
fn triples_and_counts() {
    let _ = planted::triple(3);
    assert_eq!(planted::count(3), 3);
}
"#;

/// The planted manifest with the crate `base` of the git repository `BASE`: a crate from outside the workspace.
const MANIFEST: &str = "[package]\nname = \"planted\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
[dependencies]\nbase = { git = \"file://BASE\" }\n";
const BASE: &str = "[package]\nname = \"base\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// A stand-in for `psql`: it writes down the database and its arguments, and ends with the code in `$PSQL_CODE`.
const PSQL: &str =
    "#!/bin/sh\necho \"$PGDATABASE|$PGPASSWORD|$*\" >> \"$PSQL_LOG\"\nexit \"$PSQL_CODE\"\n";

/// Runs `merge_gate.py` as on a machine with 32 cores where every change is big enough for several jobs; the
/// first argument is the room one job needs, in bytes.
const DRIVER: &str = "import os, sys
sys.path.insert(0, sys.argv[1])
import merge_gate, merge_gate_jobs
os.cpu_count = lambda: 32
merge_gate_jobs.FEW, merge_gate_jobs.ROOM = 1, int(sys.argv[2])
sys.exit(merge_gate.main(sys.argv[3:]))
";

/// The `DATABASE_URL` of the runs that set one.
const URL: Option<&str> = Some("postgres://me:s3cret@db.example:5433/planted?sslmode=disable");

/// The git repository of the crate `base`.
fn base(name: &str) -> Scratch {
    let dir = scratch(&format!("{name}-base"));
    assert_eq!(run(&dir, "git", &["init", "-q"], &[]).0, 0);
    let files = [("Cargo.toml", BASE), ("src/lib.rs", "//! base\n")];
    commit(&dir, &files, "chore: base");
    dir
}

/// The planted repository of these tests, with its change committed and the stand-in for `psql` in `target/bin`.
fn repo(name: &str, base: &Path) -> Scratch {
    use std::os::unix::fs::PermissionsExt;
    tools();
    let manifest = MANIFEST.replace("BASE", &base.display().to_string());
    let start = [("Cargo.toml", &*manifest), ("src/lib.rs", "//! planted\n")];
    let dir = planted(name, &start);
    let seen = dir.join("target/seen").display().to_string();
    let tests = TESTS.replace("SEEN", &seen);
    commit(
        &dir,
        &[("src/lib.rs", LIB), ("tests/all.rs", &tests)],
        "feat: sums",
    );
    write(&dir, &[("target/bin/psql", PSQL)]);
    let psql = dir.join("target/bin/psql");
    assert!(fs::set_permissions(psql, fs::Permissions::from_mode(0o755)).is_ok());
    dir
}

/// Run the mutants stage in `dir` through [`DRIVER`] with `room` bytes needed per job, `jobs` asked for (empty:
/// the gate chooses), a `psql` that ends with `psql_code` and `url` as `DATABASE_URL` (none: not set); results in
/// `out/<out>`.
fn gate(
    dir: &Path,
    out: &str,
    [room, jobs, psql_code]: [&str; 3],
    url: Option<&str>,
) -> (i32, String) {
    let scripts = root().join(".github/scripts").display().to_string();
    let results = dir.join("out").join(out).display().to_string();
    let old_path = std::env::var("PATH").unwrap_or_default();
    let path = format!("{}:{old_path}", dir.join("target/bin").display());
    let set = url.map(|url| format!("DATABASE_URL={url}"));
    let set = set.as_deref().unwrap_or("-uDATABASE_URL");
    let args = [set, "python3", "-I", "-B", "-c", DRIVER, &scripts, room];
    let stage = ["mutants", "--base", "main", "--out", &results];
    let envs = [
        ("CARGO_TARGET_DIR", &*dir.join("target")),
        ("PATH", Path::new(&path)),
        ("HEADLA_GATE_JOBS", Path::new(jobs)),
        ("PSQL_LOG", &*dir.join("target/psql.log")),
        ("PSQL_CODE", Path::new(psql_code)),
    ];
    run(dir, "env", &[&args[..], &stage].concat(), &envs)
}

/// The lines of a file, sorted; none when it is not there.
fn sorted(path: &Path) -> Vec<String> {
    let text = fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    lines.sort();
    lines
}

/// The verdict of the run in `out/<name>` per kind, in the order of the names.
fn verdicts(dir: &Path, name: &str) -> BTreeMap<&'static str, Vec<String>> {
    let results = dir.join("out").join(name).join("mutants/mutants.out");
    ["caught", "missed", "timeout", "unviable"]
        .map(|kind| (kind, sorted(&results.join(format!("{kind}.txt")))))
        .into()
}

/// A crate from outside the workspace is not built again: the run with one job left its build in the shared target.
fn base_is_built_once(dir: &Path) {
    let logs = fs::read_dir(dir.join("out/four/mutants/mutants.out/log"));
    let logs = logs.into_iter().flatten().flatten();
    let text = |l: &fs::DirEntry| fs::read_to_string(l.path()).unwrap_or_default();
    let built = logs.filter(|l| text(l).contains("Compiling base "));
    let built: Vec<_> = built.map(|l| l.file_name()).collect();
    assert!(built.is_empty(), "built again: {built:?}");
}

/// Every copy the planted tests ran in has its own target folder in it and its own database: `url` with
/// `_gate_<number>` after its name.
fn jobs_are_apart(dir: &Path, url: &str) {
    let (name, query) = url.split_at(url.find('?').unwrap_or(url.len()));
    let seen: BTreeSet<String> = sorted(&dir.join("target/seen")).into_iter().collect();
    let (mut databases, mut targets) = (BTreeSet::new(), BTreeSet::new());
    for line in &seen {
        let parts: Vec<&str> = line.split('|').collect();
        let (copy, target, database) = (parts[0], parts[1], parts[2]);
        assert!(copy.contains("/target/merge-gate-tree-"), "{seen:#?}");
        assert!(target.contains(".jobs/job-"), "{seen:#?}");
        assert!(targets.insert(target), "shared: {seen:#?}");
        let number = database.strip_prefix(&format!("{name}_gate_"));
        let number = number.and_then(|n| n.strip_suffix(query));
        let number = number.unwrap_or_default();
        assert!(number.parse::<u32>().is_ok(), "{seen:#?}");
        assert!(databases.insert(number.to_string()), "shared: {seen:#?}");
    }
    assert!(seen.len() > 1, "one job did all the work: {seen:#?}");
}

#[test]
fn four_jobs_give_the_verdicts_of_one_in_copies_of_their_own_and_leave_the_checkout_unchanged() {
    let base = base("jobs");
    let dir = repo("jobs", &base);
    let before = tree(&dir);
    let (code, one) = gate(&dir, "one", ["1", "1", "0"], URL);
    assert_eq!(code, 1, "{one}");
    assert!(one.contains("ran 1 job (HEADLA_GATE_JOBS)"), "{one}");
    let _ = fs::remove_file(dir.join("target/seen"));
    let (code, four) = gate(&dir, "four", ["1", "4", "0"], URL);
    assert_eq!(code, 1, "{four}");
    assert!(four.contains("ran 4 jobs (HEADLA_GATE_JOBS)"), "{four}");
    let verdict = verdicts(&dir, "one");
    assert_eq!(verdict, verdicts(&dir, "four"));
    assert_eq!(verdict["timeout"].len(), 1, "{verdict:#?}");
    assert!(!verdict["caught"].is_empty(), "{verdict:#?}");
    let triple = |m: &String| m.contains("triple") || m.contains("src/lib.rs:8:");
    assert!(verdict["missed"].iter().any(triple), "{verdict:#?}");
    let said = |text: &str| -> Vec<String> {
        let failing = text.lines().filter(|l| l.contains("src/lib.rs:"));
        failing.map(str::to_string).collect()
    };
    assert_eq!(said(&one), said(&four), "the reports differ");
    jobs_are_apart(&dir, URL.unwrap_or_default());
    base_is_built_once(&dir);
    // The password reaches `psql` through its environment, never its arguments.
    let asked = sorted(&dir.join("target/psql.log"));
    let made = asked.iter().filter(|l| l.contains("CREATE DATABASE"));
    assert_eq!(made.count(), 4, "{asked:#?}");
    let hidden = |l: &String| l.starts_with("planted|s3cret|") && l.matches("s3cret").count() == 1;
    assert!(asked.iter().all(hidden), "{asked:#?}");
    // Nothing of the four jobs is left: no file of the checkout changed, no copy stays in the target folder.
    assert_eq!(tree(&dir), before, "the checkout changed");
    let left = fs::read_dir(dir.join("target")).into_iter().flatten();
    let mut left = left.flatten().map(|e| e.path());
    let copies = left.find(|p| p.extension().is_some_and(|x| x == "jobs"));
    assert_eq!(copies, None);
}

// Closest test: the one above. It cannot be extended: it asks for its number of jobs, and here the gate chooses.
#[test]
fn without_room_or_a_database_per_job_the_gate_runs_one_job_and_says_so() {
    let base = base("one-job");
    let dir = repo("one-job", &base);
    let (code, said) = gate(&dir, "no-room", ["1000000000000000000", "", "0"], URL);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("ran 1 job: the free disk space")
            && said.contains("has no room for 4 copies"),
        "{said}"
    );
    // A `psql` that fails, and an empty address, which names no database.
    for (out, psql_code, url) in [("no-database", "1", URL), ("empty", "0", Some(""))] {
        let (code, said) = gate(&dir, out, ["1", "4", psql_code], url);
        assert_eq!(code, 1, "{said}");
        let why = "ran 1 job: no database of its own for each job";
        assert!(said.contains(why), "{said}");
        assert!(!said.contains("s3cret"), "{said}");
    }
}

// Closest test: `four_jobs_give_the_verdicts_...`. It is not extended: a further run there would pass its 50 lines.
#[test]
fn without_a_database_url_every_job_has_its_own_database_beside_the_default_one_the_tests_use() {
    let pool = fs::read_to_string(root().join("crates/db/src/pool.rs")).unwrap_or_default();
    let default = pool.split("DEFAULT_DATABASE_URL: &str = \"").nth(1);
    let default = default.and_then(|rest| rest.split('"').next());
    let base = base("default-url");
    let dir = repo("default-url", &base);
    let (code, said) = gate(&dir, "default", ["1", "4", "0"], None);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("ran 4 jobs"), "{said}");
    jobs_are_apart(&dir, default.unwrap_or_default());
}

/// What `merge_gate_jobs.plan` says for (mutants in `krate`, cores, free GiB, jobs asked for).
fn planned(krate: &str, mutants: u32, cores: u32, free: u32, asked: &str) -> String {
    let scripts = root().join(".github/scripts").display().to_string();
    let code = "import sys
sys.path.insert(0, sys.argv[1])
import merge_gate_common as common, merge_gate_jobs as jobs
m, c, f = (int(a) for a in sys.argv[2:5])
try:
    print(*jobs.plan([sys.argv[6]] * m, c, f << 30, sys.argv[5]))
except common.GateError as e:
    print('refused', e)
";
    let mutant = format!("crates/{krate}/src/lib.rs:4:7: replace * with +");
    let numbers = [mutants, cores, free].map(|n| n.to_string());
    let [m, c, f] = numbers.each_ref().map(String::as_str);
    let args = ["-I", "-B", "-c", code, &scripts, m, c, f, asked, &mutant];
    run(&root(), "python3", &args, &[]).1
}

#[test]
fn the_number_of_jobs_follows_the_mutants_the_cores_and_the_free_disk() {
    for (mutants, cores, free, asked, start) in [
        (200, 32, 500, "", "4 4 jobs"),
        (200, 12, 500, "", "3 3 jobs"),
        (200, 4, 500, "", "1 1 job: "),
        (200, 32, 30, "", "3 3 jobs: the free disk space (30 GB)"),
        (200, 32, 15, "", "1 1 job: the free disk space (15 GB)"),
        (19, 32, 500, "", "1 1 job: 19 mutants"),
        (20, 32, 500, "", "4 4 jobs"),
        (3, 1, 1, "4", "4 4 jobs (HEADLA_GATE_JOBS)"),
        (200, 32, 500, "1", "1 1 job (HEADLA_GATE_JOBS)"),
        (200, 32, 500, "5", "refused HEADLA_GATE_JOBS"),
        (200, 32, 500, "0", "refused HEADLA_GATE_JOBS"),
        (200, 32, 500, "many", "refused HEADLA_GATE_JOBS"),
    ] {
        let said = planned("db", mutants, cores, free, asked);
        assert!(said.starts_with(start), "{start:?} expected: {said}");
    }
    // The server and its web admin take twice the room.
    assert!(planned("db", 200, 32, 32, "").starts_with("4 4 jobs"));
    assert!(planned("server", 200, 32, 32, "").starts_with("2 2 jobs: the free disk space (32 GB)"));
}
