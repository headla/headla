//! The process-wide last resort for panics (OWASP ASVS 5.0.0 V16.5.4): a panic in a spawned task
//! or a thread that nothing awaits reaches the log with its message, place and thread. This test
//! binary installs the hook once; no other test in it panics on purpose.

use std::sync::Mutex;

static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn keep(line: &str) {
    if let Ok(mut log) = LOG.lock() {
        log.push(line.to_string());
    }
}

fn logged() -> Vec<String> {
    LOG.lock().map(|l| l.clone()).unwrap_or_default()
}

#[tokio::test]
async fn a_panic_in_a_task_or_a_thread_nobody_awaits_is_logged_with_its_message_and_place() {
    headla::panics::install_with(keep);
    let task = tokio::spawn(async { panic!("a background task broke") });
    assert!(task.await.is_err_and(|e| e.is_panic()), "the task panicked");
    let thread = std::thread::Builder::new()
        .name("worker-x".into())
        .spawn(|| panic!("a thread broke"))
        .map(|t| t.join());
    assert!(thread.is_ok_and(|joined| joined.is_err()));
    let lines = logged();
    let task_line = lines.iter().find(|l| l.contains("a background task broke"));
    let task_line = task_line.cloned().unwrap_or_default();
    assert!(
        task_line.contains("panic_hook.rs:"),
        "the place: {task_line}"
    );
    assert!(task_line.starts_with("panic in thread \""), "{task_line}");
    let thread_line = lines.iter().find(|l| l.contains("a thread broke"));
    let thread_line = thread_line.cloned().unwrap_or_default();
    assert!(thread_line.contains("\"worker-x\""), "{thread_line}");
}
