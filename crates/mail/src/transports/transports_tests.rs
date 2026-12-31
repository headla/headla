//! Tests of the transports: header injection through an address or a subject, and the log transport. Those of SMTP are in
//! `smtp_tests.rs`.

use super::*;

pub(super) fn rendered() -> Rendered {
    Rendered {
        subject: "Hello".into(),
        text: "Plain body".into(),
        html: "<html><body>Html body</body></html>".into(),
        message_id: "<m1@example.com>".into(),
    }
}

#[test]
fn an_address_with_a_line_break_is_refused_and_the_refusal_has_no_line_break() {
    // ASVS V1.3.11: input is sanitized before it goes to a mail system.
    let bad = [
        "a\r\nBcc: x",
        "victim@example.com\r\nBcc: attacker@example.com",
        "victim@example.com\nBcc: attacker@example.com",
        "victim@example.com>\r\nRCPT TO:<attacker@example.com",
        "Team <team@example.com>\r\nX-Evil: 1",
    ];
    for to in bad {
        for built in [
            build("Team <team@example.com>", to, &rendered()),
            build(to, "ann@example.com", &rendered()),
        ] {
            // Issue #745: the refusal names the input escaped, so it cannot split a log line or an API error.
            match built {
                Err(MailError::Refused(message)) => {
                    assert!(!message.contains(['\r', '\n']), "{to:?}: {message:?}");
                }
                other => panic!("{to:?} was not refused: {other:?}"),
            }
        }
    }
}

#[test]
fn a_subject_with_a_line_break_stays_one_header() {
    // A subject is one line whatever it holds: the header is built from one string.
    for subject in [
        "Hi\r\nBcc: attacker@example.com",
        "Hi\nBcc: attacker@example.com",
        "Hi\rBcc: attacker@example.com",
    ] {
        let mut r = rendered();
        r.subject = subject.into();
        let built = build("team@example.com", "ann@example.com", &r);
        let formatted = built
            .map(|m| String::from_utf8_lossy(&m.formatted()).to_string())
            .unwrap_or_else(|e| panic!("{subject:?} was refused: {e}"));
        assert!(no_injected_header(&formatted), "{subject:?}:\n{formatted}");
    }
}

#[test]
fn a_display_name_with_a_line_break_is_refused_or_encoded() {
    // Issue #587: a display name with a line break, bare or quoted, is refused or encoded; it never starts a header.
    // Issue #745: a built message must carry the name RFC 2047 encoded, never as raw text.
    for name in [
        "Ann\r\nBcc: attacker@example.com",
        "Ann\nBcc: attacker@example.com",
        "Ann\rBcc: attacker@example.com",
        "\"Ann\r\nBcc: attacker@example.com\"",
        "\"Ann\nBcc: attacker@example.com\"",
    ] {
        let mailbox = format!("{name} <ann@example.com>");
        for (built, field) in [
            (build(&mailbox, "ben@example.com", &rendered()), "from"),
            (build("team@example.com", &mailbox, &rendered()), "to"),
        ] {
            // Issue #868: only a refusal for the input counts, and it holds no line break; any other error fails.
            let message = match built {
                Ok(message) => message,
                Err(MailError::Refused(text)) => {
                    assert!(!text.contains(['\r', '\n']), "{name:?}: {text:?}");
                    continue;
                }
                Err(other) => panic!("{name:?} failed for another reason: {other:?}"),
            };
            let formatted = String::from_utf8_lossy(&message.formatted()).to_string();
            assert!(no_injected_header(&formatted), "{name:?}:\n{formatted}");
            // Issue #868: the name is encoded in the header that holds it, not just somewhere in the message.
            let line =
                header(&formatted, field).unwrap_or_else(|| panic!("no {field}:\n{formatted}"));
            assert!(line.contains("ann@example.com"), "{field}: {line:?}");
            let lower = line.to_ascii_lowercase();
            assert!(
                lower.contains("=?utf-8?"),
                "{name:?} is not encoded: {line:?}"
            );
            assert!(
                !line.contains("attacker@"),
                "{name:?} is raw in {field}: {line:?}"
            );
        }
    }
}

#[test]
fn a_header_is_read_with_its_folded_lines_and_only_from_the_header_part() {
    let message = "Subject: =?utf-8?b?SGk=?=\r\nFrom: Ann\r\n <ann@example.com>\r\nTo: ben@example.com\r\n\r\nFrom: body";
    assert_eq!(
        header(message, "from").as_deref(),
        Some("From: Ann <ann@example.com>")
    );
    assert_eq!(
        header(message, "To").as_deref(),
        Some("To: ben@example.com")
    );
    assert_eq!(header(message, "cc"), None);
    // A raw name next to an encoded subject is caught: the encoded word is not in the From line.
    assert!(!header(message, "from")
        .unwrap_or_default()
        .contains("=?utf-8?"));
}

/// The header `name` (any case) of a message, its folded lines joined; only the header part is read.
fn header(formatted: &str, name: &str) -> Option<String> {
    let head = formatted.split("\r\n\r\n").next().unwrap_or(formatted);
    let mut found: Option<String> = None;
    for line in head.split("\r\n") {
        let folded = line.starts_with([' ', '\t']);
        match (&mut found, folded) {
            (Some(value), true) => value.push_str(&format!(" {}", line.trim())),
            (Some(_), false) => break,
            (None, _) => {
                let lower = line.to_ascii_lowercase();
                if lower.starts_with(&format!("{}:", name.to_ascii_lowercase())) {
                    found = Some(line.to_string());
                }
            }
        }
    }
    found
}

/// True when no line of the message starts a `Bcc:` header (an injected header would).
fn no_injected_header(formatted: &str) -> bool {
    !formatted
        .split(['\r', '\n'])
        .any(|line| line.trim_start().to_ascii_lowercase().starts_with("bcc:"))
}

/// The rights of `path`, without its kind.
#[cfg(unix)]
fn rights(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[tokio::test]
async fn the_log_transport_writes_a_readable_file_and_the_real_message() {
    let id = uuid::Uuid::new_v4().simple();
    let dir = std::env::temp_dir().join(format!("headla-outbox-{id}"));
    let path = send_log(&dir, "team@example.com", "ann@example.com", &rendered()).await;
    let path = path.unwrap_or_else(|e| panic!("{e}"));
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        text.contains("To: ann@example.com")
            && text.contains("Subject: Hello")
            && text.contains("Plain body")
    );
    let eml = std::fs::read_to_string(path.with_extension("eml")).unwrap_or_default();
    assert!(
        eml.contains("multipart/alternative") && eml.contains("Html body"),
        "{eml}"
    );
    // Issue #1619: both hold a one-time link, so no other account of the machine reads them or lists the folder.
    #[cfg(unix)]
    {
        assert_eq!(rights(&dir), 0o700);
        assert_eq!(rights(&path), 0o600);
        assert_eq!(rights(&path.with_extension("eml")), 0o600);
    }
    // A message whose HTML does not show the mark (a template from a folder) carries no picture.
    assert!(!eml.contains("image/png"), "{eml}");
    // Issue #212: one that shows it carries the PNG next to the HTML, inline, named by its Content-ID.
    let mut marked = rendered();
    marked.html =
        r#"<html><body><img src="cid:headla-mark" alt="Headla">Html body</body></html>"#.into();
    let path = send_log(&dir, "team@example.com", "ann@example.com", &marked).await;
    let eml = path
        .and_then(|p| {
            std::fs::read_to_string(p.with_extension("eml"))
                .map_err(|e| MailError::Write(e.to_string()))
        })
        .unwrap_or_else(|e| panic!("{e}"));
    for part in [
        "multipart/alternative",
        "multipart/related",
        "Content-ID: <headla-mark>",
        "Content-Type: image/png",
        "Content-Disposition: inline",
        "iVBORw0KGgo",
        "Plain body",
    ] {
        assert!(eml.contains(part), "{part} is missing:\n{eml}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
