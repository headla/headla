//! `try_stored` against a small local listener: a read that failed is an error, never a missing rule.
//! Closest tests: `roles_gone::tests` hand `until_gone` a made-up `Err`; they cannot see the status check here.

use super::try_stored;
use crate::target::Target;
use std::io::{Read, Write};
use std::net::TcpListener;

const LIST: &str = r#"{"data":[]}"#;

/// Answers each connection by path: `(status, body)` for `/permissions` and for `/policies`; `None` closes the connection
/// after the headers have promised a body (a cut-off answer).
fn serve(permissions: (u16, &'static str), policies: (u16, &'static str), cut: bool) -> Target {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("addr"));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut first = String::new();
            let mut buf = [0u8; 2048];
            while !first.contains("\r\n\r\n") {
                match stream.read(&mut buf) {
                    Ok(n) if n > 0 => first.push_str(&String::from_utf8_lossy(&buf[..n])),
                    _ => break,
                }
            }
            let (status, body) = if first.contains("GET /policies") { policies } else { permissions };
            let len = if cut { body.len() + 50 } else { body.len() };
            let head = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n");
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        }
    });
    Target::Remote(base)
}

#[tokio::test]
async fn two_good_lists_are_read() {
    let t = serve((200, LIST), (200, LIST), false);
    let got = try_stored(&t, "t", "r").await;
    assert_eq!(got, Ok((serde_json::Value::Null, serde_json::Value::Null)));
}

#[tokio::test]
async fn a_503_or_429_on_policies_is_an_error() {
    for status in [503, 429] {
        let t = serve((200, LIST), (status, "{}"), false);
        let e = try_stored(&t, "t", "r").await.expect_err("must fail");
        assert!(e.contains("/policies") && e.contains(&status.to_string()), "{e}");
    }
}

#[tokio::test]
async fn a_503_or_429_on_permissions_is_an_error() {
    for status in [503, 429] {
        let t = serve((status, "{}"), (200, LIST), false);
        let e = try_stored(&t, "t", "r").await.expect_err("must fail");
        assert!(e.contains("/permissions") && e.contains(&status.to_string()), "{e}");
    }
}

#[tokio::test]
async fn a_refused_connection_is_an_error() {
    let port = TcpListener::bind("127.0.0.1:0").expect("bind").local_addr().expect("addr").port();
    let e = try_stored(&Target::Remote(format!("http://127.0.0.1:{port}")), "t", "r").await.expect_err("must fail");
    assert!(e.contains("status 0"), "{e}");
}

#[tokio::test]
async fn a_200_without_a_list_is_an_error() {
    for body in ["", "{}", r#"{"data":null}"#] {
        let t = serve((200, LIST), (200, body), false);
        assert!(try_stored(&t, "t", "r").await.is_err(), "body {body:?}");
    }
}

#[tokio::test]
async fn a_200_cut_off_in_the_body_is_an_error() {
    let t = serve((200, LIST), (200, r#"{"data":["#), true);
    assert!(try_stored(&t, "t", "r").await.is_err());
}
