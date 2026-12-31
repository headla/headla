//! How the `ui-review-403` step runs `crates/check/look/review-403/make.sh` (issue #517): with the test browser the self-test
//! itself would use and its safe flags, in a process group of its own that is killed once the script ends or runs out of time,
//! so neither a hung script nor a process it left behind holding its output open keeps the self-test waiting. Moved out of
//! `review_403_refs.rs`, which keeps the reference pictures and decides when they are made.

use super::review_403_refs::MAKE;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The longest `make.sh` may take: fetching Node.js and the packages, bundling and taking every picture.
const LIMIT: Duration = Duration::from_secs(15 * 60);

/// Run `make.sh` from the repository root (where the self-test runs), within [`LIMIT`].
pub(super) fn make() -> Result<(), String> {
    let mut command = Command::new("sh");
    command.arg(MAKE);
    with_browser(&mut command, |name| crate::env::get(name).ok())?;
    run_limited(&mut command, LIMIT)
}

/// Hand `command` the test browser and flags the self-test uses (`HEADLA_CHROMIUM`, `HEADLA_CHROMIUM_ARGS`), read from `env`:
/// `run.mjs` needs the browser named, and the self-test finds one even where the variable is not set.
fn with_browser(command: &mut Command, env: impl Fn(&str) -> Option<String>) -> Result<(), String> {
    let (chromium, flags) = crate::driver::for_script(env)?;
    command.env("HEADLA_CHROMIUM", chromium).env("HEADLA_CHROMIUM_ARGS", flags);
    Ok(())
}

/// Run `command` in a process group of its own, its output kept off the report but for the last three lines it wrote to stderr
/// when it fails. When it ends, or runs longer than `limit`, the whole group (the script and every process it started) is killed.
fn run_limited(command: &mut Command, limit: Duration) -> Result<(), String> {
    let mut child = command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start it: {e}"))?;
    let mut stderr = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut said = String::new();
        if let Some(pipe) = stderr.as_mut() {
            let _ = pipe.read_to_string(&mut said);
        }
        said
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if started.elapsed() >= limit => break Err(limit),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(format!("could not wait for it: {e}")),
        }
    };
    // Kill the whole group whether the script ended or ran out of time, before the reader is joined: a process it left behind
    // (a Chromium, an npm or esbuild helper) still holds stderr open, and the reader waits for the end of the pipe. The group id
    // stays reserved while any member lives, so this reaches only what the script started.
    let pgid = format!("-{}", child.id());
    let _ = Command::new("kill").args(["-KILL", "--", &pgid]).stderr(Stdio::null()).status();
    if status.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let tail = last_lines(&reader.join().unwrap_or_default());
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{status} ({tail})")),
        Err(limit) => Err(format!("stopped after {} s ({tail})", limit.as_secs())),
    }
}

/// The last three lines a script wrote that are not blank, after the first line that names an error when that one is earlier
/// (Node.js ends a thrown error with its stack and its version).
fn last_lines(said: &str) -> String {
    let lines: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut kept: Vec<&str> = lines.iter().rev().take(3).rev().copied().collect();
    if let Some(error) = lines.iter().find(|l| l.contains("Error")) {
        if !kept.contains(error) {
            kept.insert(0, error);
        }
    }
    kept.join(" / ")
}

#[cfg(test)]
mod tests {
    use super::*;

    // Moved from `review_403_refs.rs` with the function it tests. It runs real processes to prove the time limit and the kill of
    // every process the script started, also when the script itself ends at once and leaves a child holding stderr.
    #[test]
    fn a_script_that_hangs_is_stopped_with_its_children_and_a_failure_keeps_its_last_lines() {
        let mut hangs = Command::new("sh");
        hangs.args(["-c", "sleep 30 & sleep 30"]);
        let started = Instant::now();
        let e = run_limited(&mut hangs, Duration::from_millis(300)).unwrap_err();
        assert!(e.contains("stopped after"), "{e}");
        assert!(started.elapsed() < Duration::from_secs(10), "the child that keeps the output open was not stopped");
        let mut fails = Command::new("sh");
        fails.args(["-c", "echo zero >&2; echo one >&2; echo two >&2; echo three >&2; exit 3"]);
        let e = run_limited(&mut fails, Duration::from_secs(10)).unwrap_err();
        assert!(e.contains("one / two / three") && !e.contains("zero"), "{e}");
        // Node.js ends a thrown error with the stack, a blank line and its version: the error line itself is kept.
        let mut thrown = Command::new("sh");
        thrown.args(["-c", "echo 'Error: browser failed to start' >&2; echo '  at run.mjs:14' >&2; echo '}' >&2; echo >&2; echo 'Node.js v24' >&2; exit 1"]);
        let e = run_limited(&mut thrown, Duration::from_secs(10)).unwrap_err();
        assert!(e.contains("Error: browser failed to start") && e.contains("Node.js v24") && !e.contains(" /  / "), "{e}");
        let mut works = Command::new("sh");
        works.args(["-c", "echo fine >&2"]);
        assert_eq!(run_limited(&mut works, Duration::from_secs(10)), Ok(()));
        for (script, ends) in [("sleep 30 & exit 0", Ok(())), ("sleep 30 & echo broke >&2; exit 3", Err("broke"))] {
            let mut leaves = Command::new("sh");
            leaves.args(["-c", script]);
            let started = Instant::now();
            let got = run_limited(&mut leaves, Duration::from_secs(60));
            assert!(started.elapsed() < Duration::from_secs(10), "{script}: a child left holding stderr kept the step waiting");
            match ends {
                Ok(()) => assert_eq!(got, Ok(())),
                Err(said) => assert!(got.as_ref().is_err_and(|e| e.contains(said)), "{script}: {got:?}"),
            }
        }
    }

    // The closest test is the one above, which starts scripts but hands them no browser; this one checks what the command gets
    // where `HEADLA_CHROMIUM` is not set, which the one above cannot set up without changing the environment of every test.
    #[test]
    fn the_script_gets_the_browser_the_self_test_finds_and_its_safe_flags() {
        let dir = std::env::temp_dir().join(format!("review-403-browser-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("chromium"), b"").unwrap();
        let path = dir.to_string_lossy().into_owned();
        let env = |name: &str| match name {
            "PATH" => Some(path.clone()),
            // The build machine names a flag without its dashes, as the driver's browser library takes it; a script needs them.
            "HEADLA_CHROMIUM_ARGS" => Some("no-sandbox --lang=en".to_string()),
            _ => None,
        };
        let mut command = Command::new("sh");
        with_browser(&mut command, env).unwrap();
        let got = |name: &str| {
            let value = command.get_envs().find(|(key, _)| key.to_str() == Some(name)).and_then(|(_, value)| value);
            value.map(|v| v.to_string_lossy().into_owned()).unwrap_or_default()
        };
        assert_eq!(got("HEADLA_CHROMIUM"), dir.join("chromium").to_string_lossy());
        let flags = got("HEADLA_CHROMIUM_ARGS");
        assert!(flags.contains("--headless=old") && flags.contains("--use-mock-keychain"), "{flags}");
        assert!(flags.ends_with("--no-sandbox --lang=en"), "the flags of the environment come last, with dashes: {flags}");
        assert!(flags.split(' ').all(|f| f.starts_with("--")), "a flag without dashes is a page to open for the script: {flags}");
        let mut none = Command::new("sh");
        let e = with_browser(&mut none, |_: &str| None).unwrap_err();
        assert!(e.contains("HEADLA_CHROMIUM"), "no browser anywhere is named as the fault: {e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
