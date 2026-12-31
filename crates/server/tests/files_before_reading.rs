//! Who may not upload is told so before the first byte of the form is read (issue #1488; ASVS 5.0.0 V5.2.1, V15.2.2).
//!
//! New file: the closest tests, `by_grants` (files.rs) and `bad_forms` (files_refused.rs, the `415` and `400` of a caller who may upload), send
//! a whole form through the router, so they cannot see when it is read, and both files are at the 300-line limit.

mod common;

use common::api::{as_admin, person_in_new_role};
use common::{code, send, socket};
use headla::libs::core::Caller;
use headla_testkit::with_env;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// The first bytes of a form whose head promises 100,000.
const START: &str =
    "--x\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\n\r\nthe first bytes";

/// Send the head of an upload with one `extra` header and `body`, and no more. What the server answers before the rest comes, read until
/// `wanted` is in it, the connection is closed or 20 seconds pass.
async fn begin(
    addr: SocketAddr,
    token: Option<&str>,
    (extra, body): (&str, &str),
    wanted: &str,
) -> String {
    let auth = token.map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
    let head = format!(
        "POST /files HTTP/1.1\r\nHost: x\r\n{auth}{extra}Content-Type: multipart/form-data; boundary=x\r\nContent-Length: 100000\r\n\r\n"
    );
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all((head + body).as_bytes()).await.unwrap();
    let mut got = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(20), async {
        while !String::from_utf8_lossy(&got).contains(wanted) {
            if stream.read_buf(&mut got).await.unwrap_or(0) == 0 {
                break;
            }
        }
    })
    .await;
    String::from_utf8_lossy(&got).to_string()
}

/// A client that sends `Expect: 100-continue` is told `100 Continue` at the moment the server starts to read the body, so an answer
/// without it shows that nothing was read.
const ASKS_FIRST: (&str, &str) = ("Expect: 100-continue\r\n", "");

#[tokio::test]
async fn who_may_not_upload_is_refused_before_the_form_is_read() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let no_grant = person_in_new_role(&s, &admin, "No files").await;
        let system = Caller::system(None);
        let made = s.api_tokens.create("Script", "author", None, &system).await;
        let of_nobody = made.unwrap().secret;
        let addr = socket::serve(s.clone()).await;
        let plain = "Your role can't do this.";
        for (token, reason) in [
            (None, plain),
            (Some(no_grant.as_str()), plain),
            (
                Some(of_nobody.as_str()),
                "This API token was made by no person",
            ),
        ] {
            for sent in [("", START), ASKS_FIRST] {
                let answer = begin(addr, token, sent, reason).await;
                assert!(answer.starts_with("HTTP/1.1 403"), "{sent:?}: {answer:?}");
                assert!(answer.contains(reason), "{sent:?}: {answer:?}");
            }
            // The right comes first, so the wrong form is not what is answered.
            let wrong_form = send(&s, "POST", "/files", token, json!({"a": 1})).await;
            assert_eq!(
                (wrong_form.status, code(&wrong_form)),
                (403, json!("PERMISSION_DENIED"))
            );
        }
        // Who may upload is asked for the bytes, and a wrong form is still what it was.
        let go_on = begin(addr, Some(&admin), ASKS_FIRST, "\r\n\r\n").await;
        assert!(go_on.starts_with("HTTP/1.1 100"), "{go_on:?}");
        let no_form = send(&s, "POST", "/files", Some(&admin), Value::Null).await;
        assert_eq!(no_form.status, 415, "{}", no_form.body);
    })
    .await;
}
