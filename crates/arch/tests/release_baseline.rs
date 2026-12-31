//! The script that makes the baseline of a release, `.github/scripts/release-baseline.sh`, run in a planted tree with a `cargo` that
//! only writes what the real one would (issue #1014): `--fixture-only` changes `release/fixture.sql` and nothing else, no argument
//! remakes every file, and any other argument is refused before anything runs.
//!
//! The closest tests are `compat_release.rs`, which reads the text of the script and does not run it, and `release_script.rs`, whose
//! planted tree is made for the Python helper; neither can be extended, because this one needs stand-ins for the programs the script calls.

use headla_arch::source_scan::root;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SCRIPT: &str = ".github/scripts/release-baseline.sh";

/// Every file of `release/` that the script may write.
const FILES: [&str; 6] = [
    "THIRD-PARTY-LICENSES.html",
    "answers.json",
    "breaking.txt",
    "fixture.sql",
    "openapi.json",
    "version.txt",
];

/// Stands in for cargo: notes the call, and writes the files that the `bless` test it is asked for writes.
const CARGO: &str = r#"#!/bin/sh
echo "cargo $*" >> calls.txt
case "$*" in
  *bless_the_release_fixture*) echo new > release/fixture.sql ;;
  *bless_the_release_baseline*) echo new > release/fixture.sql; echo new > release/answers.json ;;
esac
"#;

/// A planted tree: the real script, stand-ins for what it calls (`scan` for the attack scan), and a `release/` whose files all
/// hold `# old`.
fn planted(name: &str, scan: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("baseline-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let script = fs::read_to_string(root().join(SCRIPT)).unwrap_or_default();
    let mut files = vec![
        (SCRIPT.to_string(), script.as_str()),
        ("bin/cargo".into(), CARGO),
        ("bench/run.sh".into(), "echo bench >> calls.txt\n"),
        ("bench/run-large.sh".into(), "echo bench >> calls.txt\n"),
        (
            ".github/scripts/third-party-licenses.sh".into(),
            "echo new > \"$1\"\n",
        ),
        (".github/scripts/attack-scan.sh".into(), scan),
        ("Cargo.toml".into(), "version = \"1.2.3\"\n"),
        ("crates/api/tests/openapi.golden.json".into(), "new\n"),
    ];
    files.extend(FILES.map(|f| (format!("release/{f}"), "# old\nold break\n")));
    for (file, text) in files {
        let path = dir.join(file);
        let folder = path.parent().unwrap_or(&dir);
        assert!(fs::create_dir_all(folder).is_ok() && fs::write(&path, text).is_ok());
    }
    let made = Command::new("chmod")
        .args(["+x", "bin/cargo"])
        .current_dir(&dir)
        .status();
    assert!(made.is_ok_and(|s| s.success()), "chmod is needed");
    dir
}

/// What a run of the script did: its exit code, what it wrote to standard error, the files of `release/` that changed and the
/// programs it called.
struct Ran {
    code: Option<i32>,
    error: String,
    changed: Vec<&'static str>,
    calls: Vec<String>,
}

fn run(name: &str, args: &[&str]) -> Ran {
    run_with_scan(name, args, "echo attack scan >> calls.txt\n")
}

/// [`run`] with an attack scan that does `scan`.
fn run_with_scan(name: &str, args: &[&str], scan: &str) -> Ran {
    let dir = planted(name, scan);
    let path = std::env::var("PATH").unwrap_or_default();
    let out = Command::new("sh")
        .arg(SCRIPT)
        .args(args)
        .env("PATH", format!("{}:{path}", dir.join("bin").display()))
        .current_dir(&dir)
        .output()
        .unwrap_or_else(|e| panic!("sh is needed: {e}"));
    let text = |file: &Path| fs::read_to_string(dir.join(file)).unwrap_or_default();
    let ran = Ran {
        code: out.status.code(),
        error: String::from_utf8_lossy(&out.stderr).into_owned(),
        changed: FILES
            .into_iter()
            .filter(|f| text(&Path::new("release").join(f)) != "# old\nold break\n")
            .collect(),
        calls: text(Path::new("calls.txt"))
            .lines()
            .map(str::to_string)
            .collect(),
    };
    let _ = fs::remove_dir_all(&dir);
    ran
}

#[test]
fn the_fixture_only_mode_changes_the_fixture_and_nothing_else() {
    let ran = run("fixture", &["--fixture-only"]);
    assert_eq!(ran.code, Some(0), "{}", ran.error);
    assert_eq!(ran.changed, ["fixture.sql"]);
    assert_eq!(
        ran.calls,
        ["cargo test -p headla --test upgrade --locked -- --ignored --exact bless_the_release_fixture"]
    );
}

#[test]
fn an_unknown_argument_is_refused_before_anything_runs() {
    let refused: [&[&str]; 7] = [
        &["--fixture"],
        &["--fixture_only"],
        &["fixture-only"],
        &["--help"],
        &[""],
        &["--fixture-only", "extra"],
        &["--fixture-only", "--fixture-only"],
    ];
    for (n, args) in refused.iter().enumerate() {
        let ran = run(&format!("refused-{n}"), args);
        assert_eq!(ran.code, Some(2), "{args:?}: {}", ran.error);
        assert_eq!(ran.changed, Vec::<&str>::new(), "{args:?}");
        assert_eq!(ran.calls, Vec::<String>::new(), "{args:?}");
        assert!(
            ran.error.contains(&args.join(" ")) && ran.error.contains("usage:"),
            "{args:?}: {}",
            ran.error
        );
    }
}

#[test]
fn no_argument_runs_the_benchmarks_and_the_attack_scan_and_remakes_every_file() {
    let ran = run("full", &[]);
    assert_eq!(ran.code, Some(0), "{}", ran.error);
    assert_eq!(ran.changed, FILES);
    let first = ["bench", "bench", "attack scan"];
    assert_eq!(ran.calls[..3], first, "{:?}", ran.calls);
}

// Issue #501: `an_unknown_argument_is_refused_before_anything_runs` is the closest test; it cannot be extended, because there no
// program runs at all.
#[test]
fn a_failed_attack_scan_stops_the_release_before_anything_is_written() {
    let ran = run_with_scan("scan-fails", &[], "exit 1\n");
    assert_eq!(ran.code, Some(1), "{}", ran.error);
    assert_eq!(ran.changed, Vec::<&str>::new());
    assert_eq!(ran.calls, ["bench", "bench"]);
}
