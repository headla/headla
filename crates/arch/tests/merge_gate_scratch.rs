//! The merge gate's scratch copy (`.github/scripts/merge_gate_scratch.py`, issue #726) driven directly from
//! Python on planted repositories: a gate stopped by a signal, or whose tool ends, leaves no process of the
//! tool behind (not even ones in process groups of their own); a gate killed outright is stopped by the finish
//! step (`merge_gate.py stop-left`) and by the next gate; the record names the tool before the tool starts; a
//! second gate names the holder even over older text in the lock file; a new copy keeps the times of
//! unchanged files and replaces changed ones.
//!
//! Closest test: `merge_gate_planted.rs` (a gate killed while a mutant runs). It cannot be extended: it is at
//! the 300-line limit, and each of its cases builds and mutates a crate with cargo-mutants, while these cases
//! need no cargo at all.

mod merge_gate_helpers;

use headla_arch::source_scan::root;
use merge_gate_helpers::{gone, planted, run, write};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// The driver: `python3 -I -c DRIVER <scripts> <mode> <args…>` in a planted repository.
const DRIVER: &str = r#"
import os, sys, time
sys.path.insert(0, sys.argv[1])
import merge_gate_common as common
import merge_gate_scratch as s
mode, rest = sys.argv[2], sys.argv[3:]
tree = s.scratch_tree()
TOOL = '''import os, subprocess, sys, time
kids = [subprocess.Popen(["sleep", "300"], preexec_fn=os.setpgrp).pid for _ in range(2)]
with open(sys.argv[1] + ".new", "w") as f:
    f.write("".join(f"{p}\\n" for p in [os.getpid(), *kids]))
os.rename(sys.argv[1] + ".new", sys.argv[1])
if sys.argv[2] == "stay":
    time.sleep(300)
'''
if mode == "where":
    print(tree)
elif mode == "try":
    try:
        with s.held(tree):
            print("held")
    except common.GateError as e:
        print(e)
else:
    with s.held(tree):
        if mode == "run":
            print(s.run_in(tree, ["python3", "-I", "-c", TOOL, *rest], dict(os.environ)))
        elif mode == "record":
            print(s.run_in(tree, ["sh", "-c", 'cat "$0.pid"; echo "$$"', str(tree)], dict(os.environ))[1])
        elif mode == "hold":
            open(rest[0], "w").close()
            time.sleep(300)
"#;

/// The driver in `dir` in `mode`, started (stdout piped).
fn driver(dir: &Path, mode: &str, rest: &[&str]) -> Child {
    let scripts = root().join(".github/scripts").display().to_string();
    let args = [&["-I", "-B", "-c", DRIVER, &scripts, mode][..], rest].concat();
    Command::new("python3")
        .args(args)
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("python3 is needed by the merge gate tests: {e}"))
}

/// What the driver in `dir` in `mode` said when it ended.
fn driven(dir: &Path, mode: &str, rest: &[&str]) -> String {
    let out = driver(dir, mode, rest).wait_with_output();
    let out = out.unwrap_or_else(|e| panic!("driver {mode}: {e}"));
    String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned()
}

/// Wait (at most 20 s) until `check` holds.
fn until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether the process `pid` still runs (a zombie does not).
fn alive(pid: &str) -> bool {
    let (code, state) = run(Path::new("/"), "ps", &["-o", "stat=", "-p", pid], &[]);
    code == 0 && !state.trim().is_empty() && !state.trim().starts_with('Z')
}

/// A planted repository and the file the tool writes its own and its children's process ids to.
fn repo(name: &str) -> (merge_gate_helpers::Scratch, PathBuf) {
    let dir = planted(name, &[("src/lib.rs", "//! planted\n")]);
    let pids = dir.join("target/pids");
    assert!(fs::create_dir_all(dir.join("target")).is_ok());
    (dir, pids)
}

/// The driver running the tool in `dir` that stays; it has written its process ids (tool first).
fn tool_running(dir: &Path, pids: &Path) -> (Child, Vec<String>) {
    let _ = fs::remove_file(pids);
    let gate = driver(dir, "run", &[&pids.display().to_string(), "stay"]);
    until("the tool started", || pids.exists());
    let listed = fs::read_to_string(pids).unwrap_or_default();
    let listed: Vec<String> = listed.lines().map(str::to_string).collect();
    assert_eq!(listed.len(), 3, "{listed:?}");
    assert!(listed.iter().all(|p| alive(p)), "{listed:?}");
    (gate, listed)
}

/// Every process the tool started is gone.
fn all_gone(listed: &[String]) {
    let left: Vec<&String> = listed.iter().filter(|p| !gone(p)).collect();
    assert!(left.is_empty(), "still running: {left:?} of {listed:?}");
}

#[test]
fn a_gate_stopped_by_a_signal_or_whose_tool_ends_leaves_no_process_behind() {
    let (dir, pids) = repo("signal");
    for signal in ["TERM", "INT", "HUP"] {
        let (mut gate, listed) = tool_running(&dir, &pids);
        let (code, said) = run(&dir, "kill", &["-s", signal, &gate.id().to_string()], &[]);
        assert_eq!(code, 0, "{said}");
        let _ = gate.wait();
        all_gone(&listed);
    }
    // A tool that ends at once still leaves its children: the gate stops them before it returns.
    let _ = fs::remove_file(&pids);
    let said = driven(&dir, "run", &[&pids.display().to_string(), "leave"]);
    let listed = fs::read_to_string(&pids).unwrap_or_default();
    let listed: Vec<String> = listed.lines().map(str::to_string).collect();
    assert_eq!(listed.len(), 3, "{said}");
    all_gone(&listed);
}

#[test]
fn a_gate_killed_outright_is_stopped_by_the_finish_step_and_by_the_next_gate() {
    let (dir, pids) = repo("killed");
    let tree = PathBuf::from(driven(&dir, "where", &[]).trim());
    let record = PathBuf::from(format!("{}.pid", tree.display()));
    for finish_step in [true, false] {
        let (mut gate, listed) = tool_running(&dir, &pids);
        // A copy one of its jobs worked in (issue #1063): it goes too, so killed runs never fill the disk.
        let jobs = PathBuf::from(format!("{}.jobs", tree.display()));
        write(&jobs, &[("copy/src/lib.rs", "//! mutant\n")]);
        let (code, said) = run(&dir, "kill", &["-s", "KILL", &gate.id().to_string()], &[]);
        assert_eq!(code, 0, "{said}");
        let _ = gate.wait();
        assert!(listed.iter().all(|p| alive(p)), "{listed:?}");
        let named = fs::read_to_string(&record).unwrap_or_default();
        assert_eq!(named.trim(), listed[0], "the record does not name the tool");
        let said = if finish_step {
            let script = root().join(".github/scripts/merge_gate.py");
            let script = script.display().to_string();
            let target = dir.join("target");
            let env = [("CARGO_TARGET_DIR", target.as_path())];
            run(&dir, "python3", &["-I", &script, "stop-left"], &env).1
        } else {
            driven(&dir, "try", &[])
        };
        all_gone(&listed);
        assert!(!record.exists(), "{said}");
        assert!(!jobs.exists(), "a job's copy was left: {said}");
    }
}

#[test]
fn the_record_names_the_tool_before_the_tool_starts() {
    let (dir, _) = repo("record");
    let said = driven(&dir, "record", &[]);
    let lines: Vec<&str> = said
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(lines.len(), 2, "{said}");
    assert!(lines[1].parse::<u32>().is_ok(), "{said}");
    assert_eq!(lines[0], lines[1], "{said}");
}

#[test]
fn a_second_gate_names_the_holder_even_over_older_text_in_the_lock() {
    let (dir, _) = repo("lock");
    let tree = driven(&dir, "where", &[]).trim().to_string();
    let lock = format!("{tree}.lock");
    assert!(fs::write(&lock, "123456789012345678901234567890123456789\n").is_ok());
    let ready = dir.join("target/ready");
    let mut holder = driver(&dir, "hold", &[&ready.display().to_string()]);
    until("the holder holds the copy", || ready.exists());
    let said = driven(&dir, "try", &[]);
    let _ = holder.kill();
    let _ = holder.wait();
    assert!(
        said.contains(&format!("(process {})", holder.id())),
        "{said}"
    );
}

/// The time `path` was last written.
fn written(path: &Path) -> SystemTime {
    let meta = fs::metadata(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)
}

#[test]
fn a_new_copy_keeps_the_times_of_unchanged_files_and_replaces_changed_ones() {
    let (dir, _) = repo("copy");
    write(
        &dir,
        &[
            ("src/same.rs", "//! same\n"),
            ("src/edited.rs", "//! old\n"),
        ],
    );
    let tree = PathBuf::from(driven(&dir, "where", &[]).trim());
    let said = driven(&dir, "copy", &[]);
    let (same, mutated) = (tree.join("src/same.rs"), tree.join("src/lib.rs"));
    let before = written(&same);
    std::thread::sleep(Duration::from_millis(1100));
    // A mutant a killed run left in the copy, a file of an older tree, and an edit of the tree.
    write(
        &tree,
        &[
            ("src/lib.rs", "//! mutant\n"),
            ("src/stray.rs", "//! stray\n"),
        ],
    );
    let mutant_written = written(&mutated);
    write(&dir, &[("src/edited.rs", "//! new\n")]);
    let again = driven(&dir, "copy", &[]);
    assert_eq!(written(&same), before, "{said}{again}");
    assert!(written(&mutated) > mutant_written, "{again}");
    let read = |p: &str| fs::read_to_string(tree.join(p)).unwrap_or_default();
    assert_eq!(read("src/lib.rs"), "//! planted\n");
    assert_eq!(read("src/edited.rs"), "//! new\n");
    assert!(!tree.join("src/stray.rs").exists(), "{again}");
}
