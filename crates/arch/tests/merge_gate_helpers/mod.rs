//! What the merge gate tests share (`merge_gate_planted.rs`, `merge_gate_features.rs`, `merge_gate_verdicts.rs`
//! and others): a run of `.github/scripts/merge_gate.py`, a scratch folder, a temporary git repository with
//! `main` and a branch `change` to commit on, and the gate's pinned tools installed once.

#![allow(dead_code)]

use headla_arch::source_scan::root;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod headla;
mod results;
mod tree;
// Not every test file that holds these helpers copies Headla.
#[allow(unused_imports)]
pub use headla::{headla_copy, headla_copy_in, shown};
// Not every test file that holds these helpers plants results of cargo-mutants.
#[allow(unused_imports)]
pub use results::{build_log, mutants_out};
// Not every test file that holds these helpers lists or copies a tree.
#[allow(unused_imports)]
pub use tree::{copy_files, copy_tracked, product_files, read, tracked_files, tree, tree_files};

/// Whether an inherited variable belongs to an outer `cargo llvm-cov` run: the planted cargo runs start
/// without it, as on a plain machine (an inherited compiler wrapper starts the coverage tool again and again).
fn outer_coverage_variable(key: &str) -> bool {
    key.starts_with("CARGO_LLVM_COV")
        || key.starts_with("RUSTC_") && key.ends_with("WRAPPER")
        || key == "LLVM_PROFILE_FILE"
        || key.contains("RUSTFLAGS")
}

/// The command `program args` in `dir` with `envs` set and without an outer coverage run's variables.
fn command_in(dir: &Path, program: &str, args: &[&str], envs: &[(&str, &Path)]) -> Command {
    let mut command = Command::new(program);
    command.args(args).current_dir(dir);
    for (key, _) in std::env::vars().filter(|(k, _)| outer_coverage_variable(k)) {
        command.env_remove(key);
    }
    for (key, value) in envs {
        command.env(key, value);
    }
    command
}

/// Run a program in `dir` with `envs` set; (exit code, stdout + stderr).
pub fn run(dir: &Path, program: &str, args: &[&str], envs: &[(&str, &Path)]) -> (i32, String) {
    let out = command_in(dir, program, args, envs)
        .output()
        .unwrap_or_else(|e| panic!("{program} is needed by the merge gate tests: {e}"));
    let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
    (out.status.code().unwrap_or(-1), text)
}

/// Run `merge_gate.py <args>` in the folder of the test; the exit code and what it said.
pub fn gate(args: &[&str]) -> (i32, String) {
    let script = root().join(".github/scripts/merge_gate.py");
    let script = script.display().to_string();
    run(
        &root(),
        "python3",
        &[&["-I", &script][..], args].concat(),
        &[],
    )
}

/// The temporary folder of one test; it is removed when the test ends, also when an assertion fails.
pub struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An empty folder of its own for one test.
pub fn scratch(name: &str) -> Scratch {
    scratch_at(std::env::temp_dir().join(format!("merge-gate-{}-{name}", std::process::id())))
}

/// The folder `dir`, emptied, as the scratch folder of one test.
pub fn scratch_at(dir: PathBuf) -> Scratch {
    let _ = fs::remove_dir_all(&dir);
    assert!(fs::create_dir_all(&dir).is_ok());
    Scratch(dir)
}

/// Hold the folder `dir` at a fixed path for this test run through its lock file `<dir>.lock`, waiting while
/// another run holds it, so two runs on one target never empty each other's folder (issue #959). The folder is
/// held until the returned file is dropped.
pub fn hold(dir: &Path) -> fs::File {
    assert!(dir.parent().is_some_and(|p| fs::create_dir_all(p).is_ok()));
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.with_extension("lock"))
        .unwrap_or_else(|e| panic!("the lock of {} cannot be opened: {e}", dir.display()));
    assert!(lock.lock().is_ok(), "{} cannot be held", dir.display());
    lock
}

/// The target directory the tests are built in (CARGO_TARGET_DIR, or `target` of the repository), where a folder
/// that stays holds the gate's build of a copy of Headla, so the next run reuses that build (issue #959).
pub fn shared_target() -> PathBuf {
    let set = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from);
    root().join(set.unwrap_or_else(|| PathBuf::from("target")))
}

/// Write `files` under `dir` (folders made as needed), without committing them.
pub fn write(dir: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = dir.join(path);
        assert!(path.parent().is_some_and(|p| fs::create_dir_all(p).is_ok()));
        assert!(fs::write(path, text).is_ok());
    }
}

pub fn commit(dir: &Path, files: &[(&str, &str)], message: &str) {
    write(dir, files);
    let id = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let unsigned = ["-c", "commit.gpgsign=false", "commit", "-q", "-m", message];
    assert_eq!(run(dir, "git", &["add", "-A"], &[]).0, 0);
    let (code, said) = run(dir, "git", &[&id[..], &unsigned[..]].concat(), &[]);
    assert_eq!(code, 0, "{said}");
}

/// A one-crate repository (`planted`, Headla's toolchain) with `files` committed on `main`, and a branch
/// `change` checked out.
pub fn planted(name: &str, files: &[(&str, &str)]) -> Scratch {
    let dir = scratch(&format!("planted-{name}"));
    assert_eq!(run(&dir, "git", &["init", "-q", "-b", "main"], &[]).0, 0);
    let toolchain = fs::read_to_string(root().join("rust-toolchain.toml")).unwrap_or_default();
    let manifest = "[package]\nname = \"planted\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    let start = [
        ("rust-toolchain.toml", toolchain.as_str()),
        (".gitignore", "target/\nout/\n"),
        ("Cargo.toml", manifest),
    ];
    commit(&dir, &[&start[..], files].concat(), "chore: start");
    let (code, said) = run(&dir, "git", &["checkout", "-q", "-b", "change"], &[]);
    assert_eq!(code, 0, "{said}");
    dir
}

/// Run `merge_gate.py <command>` in the planted repository `dir` against `base`, with the build in
/// `dir/target` and the results in `dir/out`; the exit code and what it said.
pub fn gate_in(dir: &Path, command: &str, base: &str) -> (i32, String) {
    let out = dir.join("out").display().to_string();
    gate_at(dir, dir, &[command, "--base", base, "--out", &out])
}

/// Start `merge_gate.py <command>` in the planted repository `dir` as [`gate_in`] does, in a process group
/// of its own (the group id is the child's id), so a test can stop it and every tool it started at once.
pub fn gate_started(dir: &Path, command: &str, base: &str) -> std::process::Child {
    use std::os::unix::process::CommandExt;
    let script = root().join(".github/scripts/merge_gate.py");
    let (script, out) = (script.display().to_string(), dir.join("out"));
    let out = out.display().to_string();
    let args = ["-I", &script, command, "--base", base, "--out", &out];
    let target = dir.join("target");
    command_in(dir, "python3", &args, &[("CARGO_TARGET_DIR", &target)])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap_or_else(|e| panic!("python3 is needed by the merge gate tests: {e}"))
}

/// Run `merge_gate.py <args>` from the folder `cwd` inside the planted repository `dir` (build in
/// `dir/target`); the exit code and what it said.
pub fn gate_at(dir: &Path, cwd: &Path, args: &[&str]) -> (i32, String) {
    gate_built_in(&dir.join("target"), cwd, args)
}

/// Run `merge_gate.py <args>` from the folder `cwd` with the build in `target`; the exit code and what it said.
pub fn gate_built_in(target: &Path, cwd: &Path, args: &[&str]) -> (i32, String) {
    let script = root().join(".github/scripts/merge_gate.py");
    let script = script.display().to_string();
    assert!(fs::create_dir_all(cwd).is_ok());
    run(
        cwd,
        "python3",
        &[&["-I", &script][..], args].concat(),
        &[("CARGO_TARGET_DIR", target)],
    )
}

/// The result of installing the gate's pinned tools, once for all the tests of one test file: the tests run
/// in parallel threads, and parallel `cargo install` runs would write the same binary at the same time.
static TOOLS: std::sync::OnceLock<(i32, String)> = std::sync::OnceLock::new();

/// Install the gate's pinned tools (nothing to do when they are there), as the merge paths do first.
pub fn tools() {
    let (code, said) =
        TOOLS.get_or_init(|| run(&root(), "sh", &[".github/scripts/gate-tools.sh"], &[]));
    assert_eq!(*code, 0, "{said}");
}

/// Whether the process `pid` is gone, waiting for it at most 20 s: a zombie counts as gone, as it runs nothing.
pub fn gone(pid: &str) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        let (code, state) = run(Path::new("/"), "ps", &["-o", "stat=", "-p", pid], &[]);
        if code != 0 || state.trim().is_empty() || state.trim().starts_with('Z') {
            return true;
        }
        if std::time::Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
