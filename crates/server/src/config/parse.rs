//! How the text of a variable is read: on and off words, the mail transport. Pure, so each reading is tested
//! without touching the environment.

use headla_mail::Mode;
use std::path::PathBuf;

/// `HEADLA_MAIL`: `log` writes messages to the log and a folder; anything else sends by SMTP.
pub fn mail_from(kind: Option<&str>, dir: Option<&str>) -> Mode {
    match kind.map(|k| k.trim().to_lowercase()).as_deref() {
        Some("log") => Mode::Log(PathBuf::from(
            dir.filter(|d| !d.is_empty())
                .unwrap_or("target/mail-outbox"),
        )),
        _ => Mode::Smtp,
    }
}

/// `HEADLA_WORKERS`: on unless it is `0`, `false` or `no` (any case).
pub fn workers_from(value: Option<&str>) -> bool {
    !value.is_some_and(|v| matches!(v.trim().to_lowercase().as_str(), "0" | "false" | "no"))
}

/// `HEADLA_DEMO`: on for `1`, `true` or `yes` (any case).
pub fn demo_from(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "yes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_content_is_off_unless_asked_for() {
        assert!(!demo_from(None));
        assert!(!demo_from(Some("")));
        assert!(!demo_from(Some("0")));
        assert!(!demo_from(Some("no")));
        assert!(demo_from(Some("1")));
        assert!(demo_from(Some(" TRUE ")));
        assert!(demo_from(Some("yes")));
    }

    #[test]
    fn mail_goes_by_smtp_unless_the_log_transport_is_asked_for() {
        assert_eq!(mail_from(None, None), Mode::Smtp);
        assert_eq!(mail_from(Some("smtp"), None), Mode::Smtp);
        let default = Mode::Log(PathBuf::from("target/mail-outbox"));
        assert_eq!(mail_from(Some(" LOG "), None), default);
        assert_eq!(mail_from(Some("log"), Some("")), default);
        assert_eq!(
            mail_from(Some("log"), Some("/tmp/out")),
            Mode::Log(PathBuf::from("/tmp/out"))
        );
    }

    #[test]
    fn workers_run_in_the_server_unless_switched_off() {
        assert!(workers_from(None));
        assert!(workers_from(Some("1")));
        assert!(!workers_from(Some("0")));
        assert!(!workers_from(Some(" False ")));
        assert!(!workers_from(Some("no")));
    }
}
