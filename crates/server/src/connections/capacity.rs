//! How many connections are open at once (issue #1859; OWASP ASVS 5.0.0 V15.2.2). Each one is an open file for the system, and a server without
//! a free one can read no file and reach no database. So the limit stays below what the system allows, and a client beyond it waits in the
//! system until another connection ends.

use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// The files that are left for everything else: the database, Redis, stored files and calls to other machines.
const SPARE_FILES: u64 = 512;
/// The most connections, also when the system allows more: each of them takes memory.
const MOST_CONNECTIONS: u64 = 10_000;
/// The open files of a system that does not say how many it allows: what macOS allows a program unless somebody raises it.
const UNKNOWN_FILES: u64 = 256;
/// What Windows allows a program: the most handles of one process.
const WINDOWS_FILES: u64 = 16_777_216;

/// The connections that may be open at once: one permit for each.
pub type Room = Arc<Semaphore>;

/// Room for `most` connections, or for as many as the system leaves room for.
pub fn room(most: Option<usize>) -> Room {
    static OF_THE_SYSTEM: LazyLock<usize> = LazyLock::new(|| within(files()));
    Arc::new(Semaphore::new(most.unwrap_or_else(|| *OF_THE_SYSTEM)))
}

/// A place in `room`, once there is one. The semaphore is never closed, so there always comes one.
pub async fn place(room: &Room) -> Option<OwnedSemaphorePermit> {
    room.clone().acquire_owned().await.ok()
}

/// The files that this process may have open.
fn files() -> u64 {
    if cfg!(windows) {
        return WINDOWS_FILES;
    }
    allowed(&std::fs::read_to_string("/proc/self/limits").unwrap_or_default())
}

/// The files that a process with these `limits` may have open. The text is empty on a system that has no such file.
fn allowed(limits: &str) -> u64 {
    open_files(limits)
        .or_else(told_by_the_shell)
        .unwrap_or(UNKNOWN_FILES)
}

/// The open files that the process may have, as Linux writes it (`man 5 proc_pid_limits`): the first number, which holds now.
fn open_files(limits: &str) -> Option<u64> {
    let line = limits
        .lines()
        .find_map(|l| l.strip_prefix("Max open files"))?;
    number(line.split_whitespace().next()?)
}

/// The same on a system without that file, such as macOS: a program that this one starts has the same limit, and the shell of the
/// system tells its own. It gets nothing of the environment, which holds secrets.
fn told_by_the_shell() -> Option<u64> {
    let told = Command::new("/bin/sh")
        .args(["-c", "ulimit -n"])
        .env_clear()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    number(std::str::from_utf8(&told.stdout).ok()?.trim())
}

/// A limit as the system writes it.
fn number(limit: &str) -> Option<u64> {
    if limit == "unlimited" {
        return Some(u64::MAX);
    }
    limit.parse().ok()
}

/// The connections of a process that may have `files` open files: all but the spare ones, or a half when they are few.
fn within(files: u64) -> usize {
    let most = files.saturating_sub(SPARE_FILES).max(files / 2);
    usize::try_from(most.clamp(1, MOST_CONNECTIONS)).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closest test: `a_connection_beyond_the_limit_waits_until_another_ends` of `crates/server/tests/held_by_visitors.rs`, which gives the
    /// number; here it is read.
    #[test]
    fn the_connections_leave_files_for_everything_else() {
        let of = |files: u64| within(files);
        assert_eq!((of(0), of(1), of(64), of(256)), (1, 1, 32, 128));
        assert_eq!((of(1024), of(4096)), (512, 3584));
        assert_eq!((of(16_384), of(u64::MAX)), (10_000, 10_000));
        assert_eq!(of(WINDOWS_FILES), 10_000);
        let limits = |now: &str| {
            format!("Limit   Soft Limit   Hard Limit   Units\nMax processes   7   8   processes\nMax open files            {now}                 524288               files     \n")
        };
        assert_eq!(open_files(&limits("1024")), Some(1024));
        assert_eq!(open_files(&limits("unlimited")), Some(u64::MAX));
        assert_eq!(open_files(&limits("many")), None);
        assert_eq!(open_files(""), None);
    }

    /// Closest test: the one above, whose numbers are made up. Both ways to ask have to give the limit of this very process, whatever it is.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_limit_of_this_process_is_read() {
        let limits = std::fs::read_to_string("/proc/self/limits").unwrap();
        let real = open_files(&limits).expect("Linux says how many files a process may open");
        assert_eq!(files(), real);
        assert_eq!(told_by_the_shell(), Some(real));
        assert_ne!(
            real, UNKNOWN_FILES,
            "the next line proves nothing with this limit"
        );
        assert_eq!(
            allowed(""),
            real,
            "a system without that file asks the shell"
        );
        assert_eq!(room(None).available_permits(), within(real));
        assert_eq!(room(Some(7)).available_permits(), 7);
    }
}
