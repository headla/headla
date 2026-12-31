//! The last resort for the whole process (OWASP ASVS 5.0.0 V16.5.4): whatever panics, in a
//! request, a job, a background loop, a task nobody awaits or a thread, the message and the place
//! go to the log, never only to a terminal that may not exist. The request handlers (`CatchPanicLayer`
//! in `headla-api`) and the job handlers (`headla-jobs`) turn their panics into an answer and a failed
//! job; this hook is behind them for everything else, so no error detail is lost.

use std::panic::PanicHookInfo;

/// The log line of a panic: what it said, where, and in which thread.
pub fn describe(info: &PanicHookInfo<'_>) -> String {
    let message = headla_jobs::panic_message(info.payload());
    let place = info
        .location()
        .map(|l| format!("{}:{}", l.file(), l.line()))
        .unwrap_or_else(|| "an unknown place".into());
    let thread = std::thread::current();
    format!(
        "panic in thread \"{}\" at {place}: {message}",
        thread.name().unwrap_or("unnamed")
    )
}

/// Send the line of every panic to `log` from now on.
pub fn install_with(log: fn(&str)) {
    std::panic::set_hook(Box::new(move |info| log(&describe(info))));
}

/// Log every panic of the process as an error.
pub fn install() {
    install_with(|line| tracing::error!("{line}"));
}
