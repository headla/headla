//! A receiver of webhooks for tests and for the self-test: it listens on this machine, answers each request with the next status of
//! a script (then with a fixed one) and keeps what it was sent: the headers (names in lower case) and the body. It is the one place
//! a test or a self-test step waits for a delivery (issue #989): the wait wakes on each request it hears and ends at a deadline long
//! enough for a loaded build machine, never after a fixed number of short polls.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// One request the receiver got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub headers: HashMap<String, String>,
    pub body: String,
}

impl Seen {
    pub fn header(&self, name: &str) -> &str {
        self.headers.get(name).map(String::as_str).unwrap_or("")
    }
}

#[derive(Debug, Default)]
struct State {
    script: VecDeque<u16>,
    seen: Vec<Seen>,
}

/// What the listening task and the receiver share: the state, and the signal a wait wakes on when a request comes.
#[derive(Debug, Default)]
struct Shared {
    state: Mutex<State>,
    heard: tokio::sync::Notify,
}

/// A running receiver; it stops listening when it is dropped.
#[derive(Debug)]
pub struct Receiver {
    /// Where to send to (`http://127.0.0.1:<port>/hook`).
    pub url: String,
    shared: Arc<Shared>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Receiver {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn parse(head: &str, body: Vec<u8>) -> Seen {
    let headers = head
        .lines()
        .skip(1)
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    Seen {
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    }
}

/// Read one request: the head, then as many body bytes as `content-length` says.
async fn read_request(stream: &mut TcpStream) -> Option<Seen> {
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    let end = loop {
        let n = stream.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
    };
    let head = String::from_utf8_lossy(&data[..end]).into_owned();
    let want = head
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = data[end..].to_vec();
    while body.len() < want {
        let n = stream.read(&mut buf).await.ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&buf[..n]);
    }
    Some(parse(&head, body))
}

/// Answer one connection: keep the request and send the next status of the script.
async fn serve(mut stream: TcpStream, shared: Arc<Shared>, then: u16) {
    let Some(seen) = read_request(&mut stream).await else {
        return;
    };
    let status = {
        let Ok(mut s) = shared.state.lock() else {
            return;
        };
        s.seen.push(seen);
        s.script.pop_front().unwrap_or(then)
    };
    shared.heard.notify_waiters();
    // A redirect leads back to the receiver, so a client that follows one is heard a second time.
    let location = match status {
        300..=399 => "location: /hook\r\n",
        _ => "",
    };
    let reply = format!(
        "HTTP/1.1 {status} Answer\r\n{location}content-length: 0\r\nconnection: close\r\n\r\n"
    );
    let _ = stream.write_all(reply.as_bytes()).await;
    let _ = stream.shutdown().await;
}

impl Receiver {
    /// Listen on a free port: the first requests get the statuses of `script`, every later one `then`.
    pub async fn start(script: &[u16], then: u16) -> Receiver {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                script: script.iter().copied().collect(),
                seen: vec![],
            }),
            heard: tokio::sync::Notify::new(),
        });
        let listening = shared.clone();
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, listening.clone(), then));
            }
        });
        Receiver {
            url: format!("http://127.0.0.1:{port}/hook"),
            shared,
            task,
        }
    }

    /// What the receiver was sent so far, oldest first.
    pub fn seen(&self) -> Vec<Seen> {
        self.shared
            .state
            .lock()
            .map(|s| s.seen.clone())
            .unwrap_or_default()
    }

    /// Wait until `count` requests came, at most [`WORKER`](crate::wait::WORKER); whatever came is returned, so the test's
    /// assertion shows the count it saw.
    pub async fn wait_for(&self, count: usize) -> Vec<Seen> {
        self.within(crate::wait::WORKER, |s| s.len() >= count).await
    }

    /// Wait until `done` holds for what came so far, at most `limit`, and return what came. The wait wakes on each request,
    /// so it ends the moment the request it waits for is there, however long a loaded machine takes to send it.
    pub async fn within(&self, limit: Duration, done: impl Fn(&[Seen]) -> bool) -> Vec<Seen> {
        let deadline = tokio::time::Instant::now() + limit;
        loop {
            let heard = self.shared.heard.notified();
            tokio::pin!(heard);
            heard.as_mut().enable();
            let seen = self.seen();
            if done(&seen) {
                return seen;
            }
            if tokio::time::timeout_at(deadline, heard).await.is_err() {
                return self.seen();
            }
        }
    }
}

/// Send one `POST` to the receiver at `url` as a webhook delivery does, with the event header `event` and `body`, and read the
/// answer: how the tests of a wait make a request come.
pub async fn post(url: &str, event: &str, body: &str) {
    let at = url.trim_start_matches("http://").trim_end_matches("/hook");
    let Ok(mut s) = TcpStream::connect(at).await else {
        return;
    };
    let len = body.len();
    let head = format!(
        "POST /hook HTTP/1.1\r\nhost: {at}\r\nx-headla-event: {event}\r\ncontent-length: {len}\r\n\r\n{body}"
    );
    if s.write_all(head.as_bytes()).await.is_ok() {
        let mut answer = Vec::new();
        let _ = s.read_to_end(&mut answer).await;
    }
}

#[cfg(test)]
#[path = "receiver_tests.rs"]
mod tests;
