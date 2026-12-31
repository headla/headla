//! Starting and stopping the driver of WebKit (issue #390), with a shell script in the place of `xvfb-run` and the driver.
//!
//! The closest tests are those of `driver/profile.rs` (the profile folder goes with the Chromium). They cannot be extended: they
//! hold a browser handle of the Chromium library, and here a wrapper script, its child and their process group are stopped.

use super::*;
use std::path::PathBuf;

/// A script that plays `xvfb-run`: it removes its own file, makes a folder that it removes when it ends by itself, and runs
/// `child` as its driver.
fn script(name: &str, child: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("headla-webkit-{name}-{}.sh", std::process::id()));
    let text =
        format!("rm \"$0\"\nmkdir \"$0.folder\"\ntrap 'rmdir \"$0.folder\"' EXIT\n{child}\n");
    std::fs::write(&path, text).unwrap();
    path
}

/// A driver process that listens on nothing: whatever has `port` answers in its place. The shell reads `-a` as an option of its
/// own and runs the script, so no file has to be made executable.
pub fn standing_in(name: &str, child: &str, port: u16) -> (Driver, PathBuf) {
    let found = Found {
        driver: script(name, child),
        browser: PathBuf::new(),
        display: "/bin/sh".into(),
    };
    let driver = Driver::spawn(&found, port).unwrap();
    let mut folder = found.driver.into_os_string();
    folder.push(".folder");
    (driver, folder.into())
}

/// Wait until the script has made its folder and had the time to start its child.
async fn running(folder: &std::path::Path) {
    for _ in 0..100 {
        if folder.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(folder.exists(), "the script did not start");
}

/// Does any process of the group still run?
fn runs(group: u32) -> bool {
    Command::new("kill")
        .args(["-0", "--", &format!("-{group}")])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

// The closest test is `a_stopped_driver_lets_the_display_clean_up_and_leaves_no_process`; it looks at how the processes end, and
// here the environment they start with is read: from the command, because the check machine has no Wayland to take away, and from
// a real child, because the browser gets what the wrapper passes on.
#[tokio::test]
async fn the_browser_is_kept_on_the_display_in_memory_on_a_wayland_desktop() {
    let found = Found {
        driver: "/usr/bin/WebKitWebDriver".into(),
        browser: PathBuf::new(),
        display: "/bin/sh".into(),
    };
    let command = command(&found, 9);
    let set: Vec<_> = command.get_envs().collect();
    assert!(set.contains(&("GDK_BACKEND".as_ref(), Some("x11".as_ref()))));
    assert!(set.contains(&("WAYLAND_DISPLAY".as_ref(), None)));

    let child = "echo \"$GDK_BACKEND ${WAYLAND_DISPLAY-none}\" > \"$0.folder/env\"\nsleep 60";
    let (driver, folder) = standing_in("wayland", child, 9);
    running(&folder).await;
    let got = std::fs::read_to_string(folder.join("env"));
    drop(driver);
    let _ = std::fs::remove_dir_all(folder);
    assert_eq!(got.unwrap().trim(), "x11 none");
}

#[tokio::test]
async fn a_port_that_accepts_and_never_answers_ends_the_wait_in_time() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = silent.local_addr().unwrap().port();
    let (mut driver, _) = standing_in("silent", "sleep 60", port);
    let ready = driver.ready(Duration::from_millis(500));
    let said = tokio::time::timeout(Duration::from_secs(10), ready).await;
    let said = said.expect("the limit of the wait was not kept");
    assert!(said.is_err_and(|e| e.contains("did not answer within")));
}

#[tokio::test]
async fn a_stopped_driver_lets_the_display_clean_up_and_leaves_no_process() {
    let (driver, folder) = standing_in("clean", "sleep 60", 9);
    running(&folder).await;
    let group = driver.child.id();
    let started = Instant::now();
    drop(driver);
    assert!(
        started.elapsed() < STOP,
        "the clean end took the whole limit"
    );
    assert!(!folder.exists(), "the display left its temporary folder");
    assert!(!runs(group), "a process of the driver still runs");
}

#[tokio::test]
async fn a_driver_that_ignores_the_request_is_killed_when_the_time_runs_out() {
    let deaf = "sh -c 'trap \"\" TERM; while :; do sleep 1; done'";
    let (driver, folder) = standing_in("deaf", deaf, 9);
    running(&folder).await;
    let group = driver.child.id();
    let started = Instant::now();
    drop(driver);
    assert!(started.elapsed() < STOP * 2);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!runs(group), "a deaf driver still runs");
    let _ = std::fs::remove_dir(folder);
}
