//! Tests of the SMTP transport against a tiny SMTP server: a message, the sign-in, a refusal for good told from a server that is down, and
//! the machines that are never called.

use super::*;
use crate::transports::tests::rendered;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

/// The longest a call may take: one that goes to a link-local address waits for minutes.
const LIMIT: Duration = Duration::from_secs(10);

/// A tiny SMTP server: answers like a real one and keeps what was sent; nothing, when it is not done [in time](LIMIT).
async fn smtp_server(refuse_rcpt: bool) -> (u16, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| e.to_string());
    let listener = listener.unwrap_or_else(|e| panic!("{e}"));
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let serve = async move {
        let Ok((socket, _)) = listener.accept().await else {
            return String::new();
        };
        let (read, mut write) = socket.into_split();
        let mut lines = BufReader::new(read).lines();
        let mut seen = String::new();
        let _ = write.write_all(b"220 test ESMTP\r\n").await;
        let mut in_data = false;
        while let Ok(Some(line)) = lines.next_line().await {
            seen.push_str(&line);
            seen.push('\n');
            let upper = line.to_uppercase();
            let reply: &[u8] = if in_data {
                if line == "." {
                    in_data = false;
                    b"250 queued\r\n"
                } else {
                    continue;
                }
            } else if upper.starts_with("EHLO") {
                b"250-test\r\n250 AUTH PLAIN\r\n"
            } else if upper.starts_with("RCPT") && refuse_rcpt {
                b"550 no such user\r\n"
            } else if upper.starts_with("DATA") {
                in_data = true;
                b"354 go on\r\n"
            } else if upper.starts_with("QUIT") {
                let _ = write.write_all(b"221 bye\r\n").await;
                break;
            } else {
                b"250 ok\r\n"
            };
            let _ = write.write_all(reply).await;
        }
        seen
    };
    let task = async { tokio::time::timeout(LIMIT, serve).await.unwrap_or_default() };
    (port, tokio::spawn(task))
}

fn settings(port: u16) -> MailSettings {
    MailSettings {
        host: "127.0.0.1".into(),
        port,
        security: "none".into(),
        from: "Team <team@example.com>".into(),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_message_goes_through_smtp_with_both_versions() {
    let (port, server) = smtp_server(false).await;
    let sent = send_smtp(&settings(port), None, "ann@example.com", &rendered()).await;
    assert_eq!(sent, Ok(()));
    let seen = server.await.unwrap_or_default();
    assert!(seen.contains("MAIL FROM:<team@example.com>"), "{seen}");
    assert!(seen.contains("RCPT TO:<ann@example.com>"), "{seen}");
    assert!(seen.contains("Subject: Hello"), "{seen}");
    assert!(seen.contains("multipart/alternative"), "{seen}");
    assert!(!seen.contains("AUTH"), "no user name is set: {seen}");
}

#[tokio::test]
async fn a_refusal_for_good_and_a_server_that_is_down_are_told_apart() {
    let (port, _server) = smtp_server(true).await;
    let refused = send_smtp(&settings(port), None, "nobody@example.com", &rendered()).await;
    assert!(matches!(refused, Err(MailError::Refused(_))), "{refused:?}");
    let down = send_smtp(&settings(1), None, "ann@example.com", &rendered()).await;
    assert!(matches!(down, Err(MailError::Unreachable(_))), "{down:?}");
    let bad = send_smtp(&settings(port), None, "not an address", &rendered()).await;
    assert!(matches!(bad, Err(MailError::Refused(_))), "{bad:?}");
}

/// What the server of [`smtp_server`] heard, when nobody but this function has connected to it: `QUIT`.
async fn heard_by_nobody_else(port: u16, server: tokio::task::JoinHandle<String>) -> String {
    let mut own = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("the server");
    own.write_all(b"QUIT\r\n").await.expect("a line");
    server.await.unwrap_or_default()
}

/// Closest test: `a_refusal_for_good_and_a_server_that_is_down_are_told_apart`, whose server is one that may be called. `0.0.0.0` reaches
/// the server on this machine, so a call that is not refused is heard.
#[tokio::test]
async fn a_mail_server_at_an_unsuitable_address_is_refused_and_nothing_is_sent() {
    let (port, server) = smtp_server(false).await;
    for bad in ["0.0.0.0", "::", "::ffff:0.0.0.0", "169.254.169.254"] {
        let settings = MailSettings {
            host: bad.into(),
            ..settings(port)
        };
        let r = rendered();
        let sent = tokio::time::timeout(LIMIT, send_smtp(&settings, None, "ann@example.com", &r));
        match sent.await.expect("in time") {
            Err(MailError::Unreachable(why)) => assert!(why.contains("does not call"), "{why}"),
            other => panic!("{bad} was not refused: {other:?}"),
        }
    }
    assert_eq!(heard_by_nobody_else(port, server).await, "QUIT\n");
}

/// Send through a server whose name leads to `ips`, in `security`.
async fn sent_to(port: u16, security: &str, ips: &[&str]) -> Result<(), MailError> {
    let settings = MailSettings {
        host: "smtp.example.com".into(),
        security: security.into(),
        username: "mia".into(),
        ..settings(port)
    };
    let message = build(&settings.from, "ann@example.com", &rendered())?;
    let ips = ips.iter().map(|ip| ip.parse().expect("an IP")).collect();
    let sent = send_found(&settings, Some("secret"), &message, ips);
    tokio::time::timeout(LIMIT, sent).await.expect("in time")
}

/// Closest test: `a_message_goes_through_smtp_with_both_versions`, whose host is an address and not a name that leads to several.
#[tokio::test]
async fn a_name_with_a_good_address_too_is_called_there_and_a_name_without_one_is_not() {
    let (port, server) = smtp_server(false).await;
    let refused = sent_to(port, "none", &["0.0.0.0", "100.100.100.200"]).await;
    let why = refused.expect_err("no address is good").to_string();
    assert!(why.contains("does not call"), "{why}");
    let sent = sent_to(port, "none", &["169.254.169.254", "127.0.0.1"]).await;
    assert_eq!(sent, Ok(()));
    let seen = server.await.unwrap_or_default();
    // RFC 4616 section 2: the user name and the password, each after a zero byte, in base64.
    assert!(seen.contains("AUTH PLAIN AG1pYQBzZWNyZXQ="), "{seen}");
    assert!(seen.contains("Subject: Hello"), "{seen}");
    assert!(seen.ends_with("QUIT\n"), "{seen}");
}

/// Closest test: as above; its server speaks in the clear.
#[tokio::test]
async fn a_connection_that_has_to_be_encrypted_is_never_used_in_the_clear() {
    let (port, server) = smtp_server(false).await;
    let sent = sent_to(port, "starttls", &["127.0.0.1"]).await;
    let why = sent.expect_err("the server has no STARTTLS").to_string();
    assert!(why.contains("STARTTLS"), "{why}");
    let seen = server.await.unwrap_or_default();
    assert!(!seen.contains("AUTH") && !seen.contains("MAIL"), "{seen}");
}

/// Closest test: as above; it never starts TLS. The handshake names the server in the clear (RFC 6066 section 3), and `rustls` checks the
/// certificate for the name it asks for.
#[tokio::test]
async fn an_encrypted_connection_asks_for_the_certificate_of_the_name_and_not_of_the_address() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let port = listener.local_addr().expect("an address").port();
    let hello = async {
        let (mut stream, _) = listener.accept().await.expect("a connection");
        let mut record = [0; 5];
        stream.read_exact(&mut record).await.expect("a record");
        let mut rest = vec![0; usize::from(u16::from_be_bytes([record[3], record[4]]))];
        stream.read_exact(&mut rest).await.expect("its content");
        (record[0], rest)
    };
    let both = async { tokio::join!(hello, sent_to(port, "tls", &["127.0.0.1"])) };
    let ((kind, hello), sent) = tokio::time::timeout(LIMIT, both).await.expect("in time");
    // 22 is the content type "handshake" (RFC 8446 section 5.1); the server then hangs up.
    assert_eq!(kind, 22);
    let name = b"smtp.example.com";
    assert!(hello.windows(name.len()).any(|part| part == name));
    assert!(matches!(sent, Err(MailError::Unreachable(_))), "{sent:?}");
}
