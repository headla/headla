//! Tests of the mailer: rendering, the log transport, SMTP settings and sending once.

use super::*;
use crate::OutgoingMail;

const SECRET: &[u8] = b"0123456789abcdef0123456789abcdef";

fn mailer(mode: Mode, settings: MailSettings) -> Mailer {
    let source: SettingsSource = Arc::new(move || {
        let s = settings.clone();
        Box::pin(async move { Ok(s) })
    });
    Mailer::new(mode, SECRET, None, source)
}

fn job(mailer: &Mailer, template: &str, vars: &[(&str, &str)]) -> SendMail {
    let mail = OutgoingMail::new("ann@example.com", template, vars);
    SendMail::seal(&mail, mailer.jobs_box(), "m1").unwrap_or_else(|e| panic!("{e}"))
}

fn dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("headla-mailer-{name}-{}", std::process::id()))
}

#[tokio::test]
async fn the_log_mailer_writes_the_rendered_message() {
    let out = dir("log");
    let m = mailer(Mode::Log(out.clone()), MailSettings::default());
    let sent = m.deliver(job(&m, "test", &[("project", "Shop")])).await;
    assert_eq!(sent, Ok(()));
    let files: Vec<_> = std::fs::read_dir(&out)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    let txt = files
        .iter()
        .find(|p| p.extension().is_some_and(|e| e == "txt"));
    let text = txt
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    assert!(
        text.contains("Subject: Shop: test email")
            && text.contains("From: Headla <headla@localhost>"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&out);
}

fn files_in(out: &PathBuf) -> usize {
    std::fs::read_dir(out)
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
                .count()
        })
        .unwrap_or(0)
}

#[tokio::test]
async fn the_same_job_run_twice_sends_one_message_with_its_id_as_message_id() {
    let out = dir("twice");
    let m = mailer(Mode::Log(out.clone()), MailSettings::default());
    let mail = OutgoingMail::new("ann@example.com", "test", &[("project", "Shop")]);
    let job = SendMail::seal(&mail, m.jobs_box(), "0b1c2d").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.deliver(job.clone()).await, Ok(()));
    assert_eq!(
        m.deliver(job).await,
        Ok(()),
        "the repeated run is not an error"
    );
    assert_eq!(files_in(&out), 1, "one message for two runs");
    let text = std::fs::read_dir(&out)
        .ok()
        .and_then(|d| {
            d.flatten()
                .find(|e| e.path().extension().is_some_and(|x| x == "eml"))
        })
        .and_then(|e| std::fs::read_to_string(e.path()).ok())
        .unwrap_or_default();
    assert!(text.contains("Message-ID: <0b1c2d@localhost>"), "{text}");
    let other = SendMail::seal(&mail, m.jobs_box(), "9f8e7d").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.deliver(other).await, Ok(()));
    assert_eq!(files_in(&out), 2, "another message has another id");
    let _ = std::fs::remove_dir_all(&out);
}

#[tokio::test]
async fn a_message_that_failed_is_not_marked_sent_so_the_retry_sends_it() {
    let out = dir("failed");
    let m = mailer(Mode::Log(out.clone()), MailSettings::default());
    // "reset" needs a link: without it the message fails, and must stay unsent.
    let mail = OutgoingMail::new("ann@example.com", "reset", &[("project", "Shop")]);
    let job = SendMail::seal(&mail, m.jobs_box(), "failing").unwrap_or_else(|e| panic!("{e}"));
    assert!(matches!(
        m.deliver(job.clone()).await,
        Err(MailError::Template(_))
    ));
    assert!(!m.processed.seen(CONSUMER, "failing").await.unwrap_or(true));
    assert_eq!(files_in(&out), 0);
    // The mark was taken away: the retry runs (and fails for its own reason), it does not wait.
    assert!(matches!(m.deliver(job).await, Err(MailError::Template(_))));
}

/// A store that loses the record of what was sent: the worker stopped between the transport
/// taking the message and the record being written. The mark made before the send stays.
struct Stops(MemoryProcessed);

#[async_trait::async_trait]
impl Processed for Stops {
    async fn seen(&self, c: &str, id: &str) -> Result<bool, String> {
        self.0.seen(c, id).await
    }
    async fn begin(&self, c: &str, id: &str, stale: Duration) -> Result<Claim, String> {
        self.0.begin(c, id, stale).await
    }
    async fn record(&self, _: &str, _: &str) -> Result<(), String> {
        Err("the worker stopped here".into())
    }
    async fn release(&self, c: &str, id: &str) -> Result<(), String> {
        self.0.release(c, id).await
    }
}

fn stopping(out: &std::path::Path, stale: Duration) -> Mailer {
    let m = mailer(Mode::Log(out.to_path_buf()), MailSettings::default());
    m.with_processed(Arc::new(Stops(MemoryProcessed::default())))
        .sending_stale(stale)
}

fn message_ids(out: &std::path::Path) -> Vec<String> {
    let mut ids = vec![];
    for e in std::fs::read_dir(out).into_iter().flatten().flatten() {
        let text = std::fs::read_to_string(e.path()).unwrap_or_default();
        if e.path().extension().is_some_and(|x| x == "eml") {
            ids.extend(
                text.lines()
                    .filter(|l| l.starts_with("Message-ID:"))
                    .map(String::from),
            );
        }
    }
    ids
}

#[tokio::test]
async fn a_worker_that_stops_after_the_send_waits_first_and_then_sends_again_with_the_same_message_id(
) {
    let out = dir("stops");
    let m = stopping(&out, Duration::from_secs(3600));
    let mail = OutgoingMail::new("ann@example.com", "test", &[("project", "Shop")]);
    let job = SendMail::seal(&mail, m.jobs_box(), "0a0b0c").unwrap_or_else(|e| panic!("{e}"));
    // The first run sent the message; the record was lost, so the message stays marked as being sent.
    assert_eq!(m.deliver(job.clone()).await, Ok(()));
    assert_eq!(files_in(&out), 1);
    // The job runs again soon: the mark is young, so it may still be sending: wait, send nothing.
    let soon = m.deliver(job.clone()).await;
    assert!(matches!(soon, Err(MailError::Unreachable(_))), "{soon:?}");
    assert!(
        matches!(JobError::from(soon.unwrap_err()), JobError::Retry(_)),
        "a retry, after a wait"
    );
    assert_eq!(
        files_in(&out),
        1,
        "nothing was sent again while the mark is young"
    );
    // The mark is old: its run is gone and the message may have been delivered, so it is sent again,
    // with the same Message-ID, which lets a receiver drop the copy.
    let later = stopping(&out, Duration::ZERO);
    let again = SendMail::seal(&mail, later.jobs_box(), "0a0b0c").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(later.deliver(again.clone()).await, Ok(()));
    assert_eq!(
        later.deliver(again).await,
        Ok(()),
        "taken over once more: still at least once"
    );
    let ids = message_ids(&out);
    assert!(
        ids.len() >= 2 && ids.iter().all(|l| l == "Message-ID: <0a0b0c@localhost>"),
        "{ids:?}"
    );
    let _ = std::fs::remove_dir_all(&out);
}

#[tokio::test]
async fn smtp_without_settings_is_refused_for_good_and_a_missing_variable_too() {
    let m = mailer(Mode::Smtp, MailSettings::default());
    assert!(!m.ready().await);
    let none = m.deliver(job(&m, "test", &[("project", "Shop")])).await;
    assert!(matches!(none, Err(MailError::NotConfigured(_))), "{none:?}");
    let out = dir("missing");
    let l = mailer(Mode::Log(out.clone()), MailSettings::default());
    assert!(l.ready().await, "the log transport is always ready");
    let missing = l.deliver(job(&l, "reset", &[("project", "Shop")])).await;
    assert!(
        matches!(missing, Err(MailError::Template(_))),
        "{missing:?}"
    );
    let _ = std::fs::remove_dir_all(&out);
}

#[tokio::test]
async fn smtp_is_ready_with_a_server_and_a_from_address_and_opens_the_saved_password() {
    let ready = MailSettings {
        host: "smtp.example.com".into(),
        from: "team@example.com".into(),
        ..Default::default()
    };
    assert!(mailer(Mode::Smtp, ready.clone()).ready().await);
    // A password sealed for another key can't be opened: the job fails for good.
    let wrong = MailSettings {
        password_enc: Some("v1:00".into()),
        host: "127.0.0.1".into(),
        ..ready
    };
    let m = mailer(Mode::Smtp, wrong);
    let sent = m.deliver(job(&m, "test", &[("project", "Shop")])).await;
    assert!(matches!(sent, Err(MailError::Sealed(_))), "{sent:?}");
}

#[tokio::test]
async fn smtp_without_encryption_to_another_machine_is_refused_for_good() {
    let plain = MailSettings {
        host: "mail.example.com".into(),
        from: "team@example.com".into(),
        security: "none".into(),
        ..Default::default()
    };
    let m = mailer(Mode::Smtp, plain.clone());
    let refused = m.deliver(job(&m, "test", &[("project", "Shop")])).await;
    match &refused {
        Err(MailError::Refused(why)) => {
            assert!(
                why.contains("mail.example.com") && why.contains("HEADLA_ALLOW_PLAINTEXT"),
                "{why}"
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(
        matches!(JobError::from(refused.unwrap_err()), JobError::Fatal(_)),
        "no retry"
    );
    // So is a server that the operator has not listed, whatever its encryption.
    let tls = MailSettings {
        security: "tls".into(),
        ..plain
    };
    let list = OutboundHosts::parse("*.mail.example.com").unwrap();
    let m = mailer(Mode::Smtp, tls).outbound_hosts(list);
    let refused = m.deliver(job(&m, "test", &[("project", "Shop")])).await;
    assert!(
        matches!(&refused, Err(MailError::Refused(why)) if why.contains("HEADLA_OUTBOUND_HOSTS")),
        "{refused:?}"
    );
}
