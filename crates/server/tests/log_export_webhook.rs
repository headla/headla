//! The log export to a webhook (issue #116; OWASP ASVS 5.0.0 V16.4.3): each batch is one `POST` with
//! a body signed with HMAC-SHA256 and the first and last id of the batch in headers; a receiver
//! that is down or answers an error loses nothing, because the offset moves only after a `2xx`;
//! entries arrive once and in order, also after a restart. The receiver here is a small server
//! on a free port that keeps what it gets.

mod common;

use headla_db::PgExport;
use headla_net::sign::signature;
use headla_services::activity::export::run::Exporter;
use headla_services::activity::export::sinks::webhook::WebhookSink;
use headla_services::activity::export::Sink;
use headla_testkit::{with_env, Env};
use serde_json::Value;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const SECRET: &str = "0123456789abcdef0123456789abcdef-secret";

/// What the receiver was sent: the headers (lower-cased names) and the body.
#[derive(Clone, Debug)]
struct Got {
    headers: Vec<(String, String)>,
    body: String,
}

impl Got {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// A receiver that answers with the status it is told to and keeps every request.
struct Receiver {
    url: String,
    status: Arc<AtomicU16>,
    got: Arc<Mutex<Vec<Got>>>,
}

async fn serve(mut stream: TcpStream, status: u16, got: Arc<Mutex<Vec<Got>>>) {
    let mut data = vec![];
    let mut buf = [0u8; 8192];
    let (head_end, length) = loop {
        let Ok(n) = stream.read(&mut buf).await else {
            return;
        };
        if n == 0 {
            return;
        }
        data.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&data).into_owned();
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text[..end]
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            break (end + 4, length);
        }
    };
    while data.len() < head_end + length {
        let Ok(n) = stream.read(&mut buf).await else {
            return;
        };
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
    }
    let text = String::from_utf8_lossy(&data).into_owned();
    let headers = text[..head_end]
        .lines()
        .skip(1)
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    if let Ok(mut all) = got.lock() {
        all.push(Got {
            headers,
            body: text[head_end..].to_string(),
        });
    }
    let reply = format!("HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
    let _ = stream.write_all(reply.as_bytes()).await;
}

async fn receiver() -> Receiver {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/logs", listener.local_addr().unwrap());
    let status = Arc::new(AtomicU16::new(200));
    let got = Arc::new(Mutex::new(vec![]));
    let (s, g) = (status.clone(), got.clone());
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(serve(stream, s.load(Ordering::SeqCst), g.clone()));
        }
    });
    Receiver { url, status, got }
}

fn exporter(env: &Env, url: &str) -> Exporter {
    let sink: Arc<dyn Sink> = Arc::new(WebhookSink::new(url, SECRET));
    Exporter::new(PgExport { db: env.db.clone() }, vec![sink], None)
}

async fn write(env: &Env, tag: &str, n: usize) {
    for i in 0..n {
        sqlx::query("INSERT INTO headla_activity (action, collection, item) VALUES ('update', 'articles', $1)")
            .bind(format!("{tag}-{i}"))
            .execute(&env.db.pool)
            .await
            .unwrap();
    }
}

fn ids(all: &[Got]) -> Vec<i64> {
    all.iter()
        .flat_map(|g| {
            let v: Value = serde_json::from_str(&g.body).unwrap();
            v["entries"].as_array().cloned().unwrap_or_default()
        })
        .filter_map(|e| e["id"].as_i64())
        .collect()
}

#[tokio::test]
async fn a_batch_is_one_signed_post_and_arrives_once_in_order_also_after_a_restart() {
    with_env(true, |env| async move {
        let r = receiver().await;
        write(&env, "w", 3).await;
        assert!(exporter(&env, &r.url).pass().await >= 3);
        let after_first = r.got.lock().unwrap().clone();
        assert_eq!(after_first.len(), 1, "one batch, one request");
        let post = &after_first[0];
        // Signed: the receiver recomputes the HMAC over "{timestamp}.{body}" with the secret.
        let timestamp: u64 = post.header("x-headla-timestamp").unwrap().parse().unwrap();
        assert_eq!(
            post.header("x-headla-signature"),
            Some(signature(SECRET, timestamp, &post.body).as_str())
        );
        assert_ne!(
            post.header("x-headla-signature"),
            Some(signature("another secret", timestamp, &post.body).as_str())
        );
        assert_eq!(post.header("content-type"), Some("application/json"));
        let sent = ids(&after_first);
        assert_eq!(
            post.header("x-headla-first-id"),
            sent.first().map(|i| i.to_string()).as_deref()
        );
        assert_eq!(
            post.header("x-headla-last-id"),
            sent.last().map(|i| i.to_string()).as_deref()
        );
        // A restart (a new exporter) sends only what is new.
        write(&env, "x", 2).await;
        let again = exporter(&env, &r.url);
        assert_eq!(again.pass().await, 2);
        assert_eq!(again.pass().await, 0);
        let all = r.got.lock().unwrap().clone();
        let seen = ids(&all);
        assert_eq!(seen.len(), sent.len() + 2);
        assert!(
            seen.windows(2).all(|w| w[0] < w[1]),
            "in order, once each: {seen:?}"
        );
    })
    .await;
}

#[tokio::test]
async fn a_receiver_that_is_down_or_refuses_loses_nothing_and_gets_the_entries_when_it_works() {
    with_env(true, |env| async move {
        let r = receiver().await;
        write(&env, "d", 4).await;
        let export = exporter(&env, &r.url);
        // The receiver answers 500: nothing is counted as sent, the offset stays.
        r.status.store(500, Ordering::SeqCst);
        assert_eq!(export.pass().await, 0);
        let offset = |env: &Env| {
            let pool = env.db.pool.clone();
            async move {
                sqlx::query_scalar::<_, i64>("SELECT coalesce(max(last_id), 0) FROM headla_export_offsets WHERE sink = 'webhook'")
                    .fetch_one(&pool)
                    .await
                    .unwrap()
            }
        };
        assert_eq!(offset(&env).await, 0, "the offset did not move");
        // The receiver is gone altogether: the same, and the pass does not fail.
        let gone = exporter(&env, "http://127.0.0.1:1/logs");
        assert_eq!(gone.pass().await, 0);
        assert_eq!(offset(&env).await, 0);
        // It works again: the same entries are sent, once each.
        r.status.store(200, Ordering::SeqCst);
        let sent = export.pass().await;
        assert!(sent >= 4, "{sent}");
        let all = r.got.lock().unwrap().clone();
        let ok: Vec<Got> = all.iter().skip(1).cloned().collect();
        let seen = ids(&ok);
        assert!(seen.windows(2).all(|w| w[0] < w[1]), "{seen:?}");
        assert_eq!(export.pass().await, 0, "and not again");
        assert!(offset(&env).await > 0);
    })
    .await;
}
