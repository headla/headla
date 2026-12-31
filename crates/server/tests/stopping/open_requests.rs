//! What a stop does with the requests that are open when it comes (issue #1529).

use super::common::running::{files_of, free_port, Running, STOP};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// A sign-in with a wrong password.
pub const SIGN_IN: &str = r#"{"email": "nobody@example.com", "password": "wrong"}"#;

/// A request for a reset link, which queues an email.
const FORGOT: &str = r#"{"email": "editor@example.com"}"#;

/// A request to `path` whose `body` has not come yet, which the server is reading: it asked for the body.
pub fn open_request(port: u16, path: &str, body: &str) -> TcpStream {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("it listens");
    stream.set_read_timeout(Some(STOP)).expect("a limit");
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nExpect: 100-continue\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).expect("it reads");
    let mut go_on = [0; 25];
    stream.read_exact(&mut go_on).expect("it asks for the body");
    assert_eq!(&go_on, b"HTTP/1.1 100 Continue\r\n\r\n");
    stream
}

/// The whole answer to an open request, now that its `body` is sent.
pub fn finished(mut open: TcpStream, body: &str) -> String {
    open.write_all(body.as_bytes()).expect("it still reads");
    let mut answer = String::new();
    let read = open.read_to_string(&mut answer);
    assert!(read.is_ok(), "{read:?} {answer}");
    answer
}

/// Wait until the server, which was asked to stop, takes no new connection.
pub fn until_refused(port: u16) {
    let asked = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_ok() {
        assert!(asked.elapsed() < STOP / 4, "it still takes connections");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Issue #1529. Closest test: `a_server_and_a_worker_stop_in_order_on_sigterm_as_on_ctrl_c`, whose stops meet no open request, so they
/// end at once; its project is empty, so nobody can sign in there.
#[tokio::test]
async fn a_stop_answers_the_open_requests_refuses_new_ones_and_does_not_wait_for_ever() {
    headla_testkit::with_env(true, |env| async move {
        let port = free_port();
        let mails = std::env::temp_dir().join(format!("{}-mail", env.schema));
        let to_a_folder = [
            ("HEADLA_MAIL", "log"),
            ("HEADLA_MAIL_DIR", mails.to_str().expect("a plain path")),
        ];
        let args = ["serve", "--port", &port.to_string()];
        let server = Running::start(&args, &env.schema, &to_a_folder);
        let sign_in = open_request(port, "/auth/login", SIGN_IN);
        let forgot = open_request(port, "/auth/password/forgot", FORGOT);
        let mut never_ends = open_request(port, "/auth/login", SIGN_IN);
        server.signal("-TERM");
        until_refused(port);
        let answer = finished(sign_in, SIGN_IN);
        assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
        assert!(answer.contains("INVALID_CREDENTIALS"), "{answer}");
        let answer = finished(forgot, FORGOT);
        assert!(answer.starts_with("HTTP/1.1 202"), "{answer}");
        // The last request never gets its body: the stop ends all the same, and in order.
        let status = server.ended().status;
        assert_eq!(status.code(), Some(0), "{status}");
        let mut rest = Vec::new();
        let _ = never_ends.read_to_end(&mut rest);
        assert!(rest.is_empty(), "{}", String::from_utf8_lossy(&rest));
        // While that request was open the workers still ran, so the email that was asked for during the stop is sent.
        let queued = env.queued_mail().await;
        let sent = ("Done", "editor@example.com", "reset");
        let got: Vec<_> = queued.iter().map(|(a, b, c)| (&**a, &**b, &**c)).collect();
        assert_eq!(got, [sent], "a job queued during the stop");
        let _ = std::fs::remove_dir_all(mails);
        let _ = std::fs::remove_dir_all(files_of(&env.schema));
    })
    .await;
}
