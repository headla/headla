//! The Redis connection: connect lazily, retry after failures, time out every call,
//! and messages between instances (publish / subscribe).

use crate::Cache;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// How long the cache waits for Redis before it goes on without it.
pub(crate) struct Waits {
    /// For one try to connect.
    connect: Duration,
    /// For a connection, all tries together.
    connected: Duration,
    /// For the answer to a single call; a later one counts as a miss.
    pub answer: Duration,
}

/// What a running Headla waits.
pub(crate) const USUAL: Waits = Waits {
    connect: Duration::from_millis(500),
    connected: Duration::from_secs(2),
    answer: Duration::from_millis(300),
};
/// What the tests wait ([`Cache::patient`]).
pub(crate) const PATIENT: Waits = Waits {
    connect: Duration::from_secs(10),
    connected: Duration::from_secs(20),
    answer: Duration::from_secs(10),
};
/// Wait this long before trying to reach Redis again after a failure.
const RETRY_AFTER: Duration = Duration::from_secs(5);

impl Cache {
    pub(crate) async fn connection(&self) -> Option<ConnectionManager> {
        if let Some(c) = self.conn.lock().ok()?.clone() {
            return Some(c);
        }
        let client = self.client.clone()?;
        {
            let mut last = self.last_attempt.lock().ok()?;
            if last.map(|t| t.elapsed() < RETRY_AFTER).unwrap_or(false) {
                return None;
            }
            *last = Some(Instant::now());
        }
        let config = ConnectionManagerConfig::new()
            .set_number_of_retries(1)
            .set_connection_timeout(Some(self.waits.connect))
            .set_response_timeout(Some(self.waits.answer));
        let made = tokio::time::timeout(
            self.waits.connected,
            client.get_connection_manager_with_config(config),
        )
        .await;
        match made {
            Ok(Ok(c)) => {
                if let Ok(mut slot) = self.conn.lock() {
                    *slot = Some(c.clone());
                }
                Some(c)
            }
            failed => {
                self.stats.errors.fetch_add(1, Ordering::Relaxed);
                self.lost(&match failed {
                    Ok(Err(e)) => e.to_string(),
                    _ => "no answer in time".to_string(),
                });
                None
            }
        }
    }

    fn failed(&self, reason: &str) {
        self.stats.errors.fetch_add(1, Ordering::Relaxed);
        self.lost(reason);
        if let Ok(mut slot) = self.conn.lock() {
            *slot = None;
        }
        if let Ok(mut last) = self.last_attempt.lock() {
            *last = Some(Instant::now());
        }
    }

    /// Run one command; None when Redis is unreachable or too slow.
    pub(crate) async fn run<T: redis::FromRedisValue>(&self, cmd: redis::Cmd) -> Option<T> {
        let mut conn = self.connection().await?;
        if self.dirty.swap(false, Ordering::SeqCst) {
            let mut incr = redis::cmd("INCR");
            incr.arg(self.generation_key());
            let bump = incr.query_async::<i64>(&mut conn);
            if !matches!(
                tokio::time::timeout(self.waits.answer, bump).await,
                Ok(Ok(_))
            ) {
                self.dirty.store(true, Ordering::SeqCst);
                self.failed("the generation could not be bumped");
                return None;
            }
        }
        match tokio::time::timeout(self.waits.answer, cmd.query_async::<T>(&mut conn)).await {
            Ok(Ok(v)) => {
                self.recovered();
                Some(v)
            }
            Ok(Err(e)) => {
                self.failed(&e.to_string());
                None
            }
            Err(_) => {
                self.failed("no answer in time");
                None
            }
        }
    }

    /// Whether Redis answers right now.
    pub async fn is_up(&self) -> bool {
        self.run::<String>(redis::cmd("PING")).await.is_some()
    }

    /// Send a message to every instance sharing this Redis (best effort).
    pub async fn publish(&self, channel: &str, message: &str) {
        let mut c = redis::cmd("PUBLISH");
        c.arg(format!("{}{}", self.prefix, channel)).arg(message);
        let _: Option<i64> = self.run(c).await;
    }

    /// Call `on_message` for each message on `channel`. Returns when the
    /// connection drops (or Redis can't be reached); the caller retries.
    pub async fn subscribe(&self, channel: &str, on_message: impl Fn(String)) {
        use futures::StreamExt;
        let Some(client) = self.client.clone() else {
            return;
        };
        let Ok(Ok(mut pubsub)) =
            tokio::time::timeout(Duration::from_secs(2), client.get_async_pubsub()).await
        else {
            return;
        };
        if pubsub
            .subscribe(format!("{}{}", self.prefix, channel))
            .await
            .is_err()
        {
            return;
        }
        let mut stream = pubsub.into_on_message();
        while let Some(msg) = stream.next().await {
            on_message(msg.get_payload::<String>().unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Cache;
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// What a [`fake_redis`] was asked: "connected" for each connection, and the name of each command.
    type Asked = Arc<Mutex<Vec<String>>>;

    /// The address of a server that speaks as much of the protocol as these tests need: it answers INCR with `to_incr`, everything
    /// else with OK, and a PING only after `ping_after`.
    async fn fake_redis(to_incr: &'static str, ping_after: Duration) -> (String, Asked) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("redis://{}", listener.local_addr().unwrap());
        let asked = Asked::default();
        let seen = asked.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                seen.lock().unwrap().push("connected".into());
                let seen = seen.clone();
                tokio::spawn(async move {
                    let mut buf = [0; 4096];
                    while let Ok(n @ 1..) = socket.read(&mut buf).await {
                        for name in commands(&buf[..n]) {
                            seen.lock().unwrap().push(name.clone());
                            if name == "PING" {
                                tokio::time::sleep(ping_after).await;
                            }
                            let answer = if name == "INCR" { to_incr } else { "+OK" };
                            let answer = format!("{answer}\r\n");
                            if socket.write_all(answer.as_bytes()).await.is_err() {
                                return;
                            }
                        }
                    }
                });
            }
        });
        (url, asked)
    }

    /// The names of the commands in `sent`: a command is the number of its parts (`*2`), then the length and the text of each part.
    fn commands(sent: &[u8]) -> Vec<String> {
        let text = String::from_utf8_lossy(sent);
        let lines: Vec<&str> = text.split("\r\n").collect();
        let starts = (0..lines.len()).filter(|i| lines[*i].starts_with('*'));
        starts
            .filter_map(|i| lines.get(i + 2).map(|name| name.to_string()))
            .collect()
    }

    /// Closest test: `an_unreachable_tls_redis_is_just_a_miss` (`lib.rs`), where nothing answers at all.
    #[tokio::test]
    async fn a_slow_answer_is_a_miss_and_a_patient_cache_waits_for_it() {
        let (url, _) = fake_redis(":1", Duration::from_millis(600)).await;
        assert!(!Cache::new(&url, "headla:t:").is_up().await);
        assert!(Cache::new(&url, "headla:t:").patient().is_up().await);
    }

    /// A write that could not reach Redis leaves the entries there stale: the next command makes them so first.
    #[tokio::test]
    async fn after_an_outage_the_old_entries_are_made_stale_once_and_before_anything_is_read() {
        let (url, asked) = fake_redis(":1", Duration::ZERO).await;
        let cache = Cache::new(&url, "headla:t:").patient();
        cache.dirty.store(true, Ordering::SeqCst);
        assert!(cache.is_up().await);
        assert!(cache.is_up().await);
        let mut asked = asked.lock().unwrap().clone();
        asked.retain(|name| name == "INCR" || name == "PING");
        assert_eq!(asked, ["INCR", "PING", "PING"]);
        assert!(!cache.dirty.load(Ordering::SeqCst));
    }

    /// The same when Redis refuses it: nothing is read, and Redis is left alone for a while.
    #[tokio::test]
    async fn nothing_is_read_while_the_old_entries_can_not_be_made_stale() {
        let (url, asked) = fake_redis("-ERR no", Duration::ZERO).await;
        let cache = Cache::new(&url, "headla:t:").patient();
        cache.dirty.store(true, Ordering::SeqCst);
        assert!(!cache.is_up().await);
        assert!(!cache.is_up().await);
        let mut asked = asked.lock().unwrap().clone();
        asked.retain(|name| ["connected", "INCR", "PING"].contains(&name.as_str()));
        assert_eq!(asked, ["connected", "INCR"]);
        assert!(cache.dirty.load(Ordering::SeqCst));
        assert_eq!(cache.stats.errors.load(Ordering::Relaxed), 1);
    }
}
