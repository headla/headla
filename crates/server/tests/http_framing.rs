//! HTTP message framing on a real socket (issue #87; ASVS 5.0.0 V4.2.1, V4.2.2, V4.2.3, V4.2.4; RFC 9112
//! sections 6.3 and 11.2): the server reads one request the same way every other reader would, or refuses
//! it; a header value with a bare CR or a NUL is refused; the server speaks HTTP/1.1 only; and the length
//! of an answer whose body was rewritten is right. The tests talk to the served app with raw bytes.

use headla_testkit::with_env;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[path = "common/socket.rs"]
mod socket;
use socket::serve;

/// Send `raw` and read until the server closes the connection (or 5 seconds pass). Not checked against the OpenAPI document on
/// purpose: these tests read the framing (status lines, lengths) and the body of a problem, never the body of a success answer.
async fn exchange(addr: std::net::SocketAddr, raw: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(raw).await.unwrap();
    let mut got = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut got)).await;
    got
}

fn status_lines(answer: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(answer)
        .lines()
        .filter(|l| l.starts_with("HTTP/1."))
        .map(String::from)
        .collect()
}

/// V4.2.1: a request whose length is given in two ways, or twice differently, is refused or read in
/// one way only; what follows it on the connection is not run as a request of its own.
#[tokio::test]
async fn a_request_with_two_lengths_is_refused_and_nothing_is_smuggled_behind_it() {
    with_env(true, |env| async move {
        let addr = serve(Arc::new(env.offline_services())).await;
        let twice = b"POST /server/ping HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\nContent-Length: 5\r\n\r\nabcd";
        let lines = status_lines(&exchange(addr, twice).await);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("HTTP/1.1 400"), "{lines:?}");
        let bad = b"POST /server/ping HTTP/1.1\r\nHost: x\r\nContent-Length: 4, 5\r\n\r\nabcd";
        assert!(status_lines(&exchange(addr, bad).await)[0].starts_with("HTTP/1.1 400"));
        // Both a length and chunked: the classic smuggling request. The second request hidden in the
        // body must not be answered as a request of its own.
        let both = b"POST /server/ping HTTP/1.1\r\nHost: x\r\nContent-Length: 45\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n0\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n";
        let answer = exchange(addr, both).await;
        let text = String::from_utf8_lossy(&answer).to_string();
        assert!(!text.contains("/smuggled"), "{text}");
        assert!(status_lines(&answer).len() <= 1, "{:?}", status_lines(&answer));
        // A chunked coding that is not the last one cannot be framed (RFC 9112 section 6.3).
        let odd = b"POST /server/ping HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked, gzip\r\n\r\n0\r\n\r\n";
        let lines = status_lines(&exchange(addr, odd).await);
        assert!(lines.is_empty() || lines[0].starts_with("HTTP/1.1 4") || lines[0].starts_with("HTTP/1.1 5"), "{lines:?}");
    })
    .await;
}

/// V4.2.4: a header value with a bare CR or a NUL is refused, and a value with a line break cannot
/// be put in an answer.
#[tokio::test]
async fn a_header_value_with_cr_or_nul_is_refused_and_cannot_be_made() {
    with_env(true, |env| async move {
        let addr = serve(Arc::new(env.offline_services())).await;
        // The id of the request is a header that Headla stores (issue #1860), so it is tried in a request of its own (issue #1893).
        for name in ["X-Evil", "X-Request-Id"] {
            for evil in [&b"a\rb"[..], b"a\x00b", b"a\nb", b"a\r\n b"] {
                let mut raw =
                    format!("GET /server/ping HTTP/1.1\r\nHost: x\r\n{name}: ").into_bytes();
                raw.extend_from_slice(evil);
                raw.extend_from_slice(b"\r\n\r\n");
                let lines = status_lines(&exchange(addr, &raw).await);
                assert!(
                    lines.first().is_some_and(|l| l.starts_with("HTTP/1.1 400")),
                    "{name} {evil:?}: {lines:?}"
                );
            }
        }
        for value in ["a\r\nInjected: yes", "a\nb", "a\rb", "a\0b"] {
            assert!(
                axum::http::HeaderValue::from_str(value).is_err(),
                "{value:?} can be put in a header"
            );
        }
        let fine = exchange(
            addr,
            b"GET /server/ping HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(status_lines(&fine)[0].starts_with("HTTP/1.1 200"));
    })
    .await;
}

/// V4.2.3: no connection-specific header travels in HTTP/2 or HTTP/3 because there is no HTTP/2 or
/// HTTP/3: the server speaks HTTP/1.1 only, and a client that opens with the HTTP/2 preface gets no h2.
#[tokio::test]
async fn the_server_speaks_http_1_1_only() {
    with_env(true, |env| async move {
        let addr = serve(Arc::new(env.offline_services())).await;
        let preface = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n\x00\x00\x00\x04\x00\x00\x00\x00\x00";
        let answer = exchange(addr, preface).await;
        let lines = status_lines(&answer);
        let is_h2_settings = answer.len() >= 9 && answer[3] == 0x04;
        assert!(
            !is_h2_settings,
            "an HTTP/2 SETTINGS frame came back: {answer:?}"
        );
        assert!(
            lines
                .iter()
                .all(|l| l.starts_with("HTTP/1.1 4") || l.starts_with("HTTP/1.1 5")),
            "{lines:?}"
        );
        let fine = exchange(
            addr,
            b"GET /server/ping HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(
            status_lines(&fine)[0].starts_with("HTTP/1.1 200"),
            "answers are HTTP/1.1"
        );
    })
    .await;
}

/// V4.2.2: the length of an answer never conflicts with its framing. A problem whose body the server
/// rewrites (it adds the path as `instance`) has the length of the new body, or none at all (chunked).
#[tokio::test]
async fn the_length_of_a_rewritten_problem_is_the_length_of_its_body() {
    with_env(true, |env| async move {
        let addr = serve(Arc::new(env.offline_services())).await;
        let answer = exchange(
            addr,
            b"GET /items/nothing HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
        )
        .await;
        let text = String::from_utf8_lossy(&answer).to_string();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 403"), "{head}");
        assert!(
            body.contains("\"instance\""),
            "the body was rewritten: {body}"
        );
        let length = head.lines().find_map(|l| {
            l.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(|v| v.trim().parse::<usize>().unwrap())
        });
        let chunked = head
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked");
        match length {
            Some(n) => assert_eq!(n, body.len(), "{head}"),
            None => assert!(chunked, "neither a length nor chunked: {head}"),
        }
        assert!(
            !(length.is_some() && chunked),
            "both a length and chunked: {head}"
        );
    })
    .await;
}
