//! Services whose cache stops at the first write (issue #1844): a write clears the cache right after its commit, and here the cache does not
//! answer that until the test says so. So a test can give a request up at the moment its change is saved and nothing after it was done.

use crate::{Env, PUBLIC_URL, SECRET};
use headla_access::Access;
use headla_cache::Cache;
use headla_core::net::hosts::OutboundHosts;
use headla_core::ApiResult;
use headla_mail::JobOutbox;
use headla_services::auth::breach::NoSource;
use headla_services::Services;
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, Notify};

/// The cache of the services of [`Env::services_with_held_cache`]. It stores values in memory, so a stale snapshot stays until a write counts the generation up.
#[derive(Clone, Debug, Default)]
pub struct HeldCache {
    /// A write is saved and asks to clear the cache.
    saved: Arc<Notify>,
    /// The test lets it go on.
    go_on: Arc<Notify>,
    /// The other instances are told of new permissions.
    told: Arc<Notify>,
    /// What is stored, as in Redis. A write counts the generation up only when the test lets it go on, so until then the cache holds the
    /// old snapshot under the old generation.
    values: Arc<Mutex<HashMap<Vec<u8>, Vec<u8>>>>,
}

impl HeldCache {
    /// Start `change` and drop it when it is saved and waits for the cache, as the server drops a request whose client goes away. The
    /// cache answers after that.
    pub async fn give_up<T: std::fmt::Debug>(&self, change: impl Future<Output = T>) {
        tokio::select! {
            done = change => panic!("the change ended before it cleared the cache: {done:?}"),
            () = self.saved.notified() => {}
        }
        self.go_on.notify_one();
    }

    /// Wait for the answer of `change`, for which the cache does not stop, and say whether the other instances were told of new permissions.
    pub async fn stay<T>(&self, change: impl Future<Output = T>) -> (T, bool) {
        self.go_on.notify_one();
        let done = change.await;
        let told = tokio::time::timeout(Duration::ZERO, self.told()).await;
        (done, told.is_ok())
    }

    /// Wait until the change tells the other instances of the new permissions, which is the last thing it does.
    pub async fn told(&self) {
        self.told.notified().await;
    }

    /// Answer the commands of one connection: GET and SET of a value that stays until the number of a write counts up, TTL of no lock, INCR that
    /// waits for the test, and OK for the rest.
    async fn serve(self, stream: TcpStream) {
        let (read, mut write) = stream.into_split();
        let mut read = BufReader::new(read);
        while let Some(command) = read_command(&mut read).await {
            let word = command.first().map(|w| w.to_ascii_uppercase());
            let answer = match (word.as_deref(), command.get(1)) {
                (Some(b"INCR"), Some(key)) => {
                    self.saved.notify_one();
                    self.go_on.notified().await;
                    let mut values = self.values.lock().await;
                    let old = values.get(key).and_then(|v| std::str::from_utf8(v).ok());
                    let next = old.and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) + 1;
                    values.insert(key.clone(), next.to_string().into_bytes());
                    format!(":{next}\r\n").into_bytes()
                }
                (Some(b"GET"), Some(key)) => match self.values.lock().await.get(key) {
                    Some(v) => [format!("${}\r\n", v.len()).as_bytes(), v, b"\r\n"].concat(),
                    None => b"$-1\r\n".to_vec(),
                },
                (Some(b"SET"), Some(key)) if command.len() > 2 => {
                    self.values
                        .lock()
                        .await
                        .insert(key.clone(), command[2].clone());
                    b"+OK\r\n".to_vec()
                }
                (Some(b"TTL"), _) => b":-2\r\n".to_vec(),
                (Some(b"PUBLISH"), _) => {
                    self.told.notify_one();
                    b":0\r\n".to_vec()
                }
                _ => b"+OK\r\n".to_vec(),
            };
            if write.write_all(&answer).await.is_err() {
                return;
            }
        }
    }
}

/// One command: an array of bulk strings, `*2\r\n$3\r\nGET\r\n$1\r\nk\r\n`. None when the connection ends or sends something else.
async fn read_command(read: &mut (impl AsyncBufReadExt + Unpin)) -> Option<Vec<Vec<u8>>> {
    let mut line = String::new();
    read.read_line(&mut line).await.ok()?;
    let count: usize = line.strip_prefix('*')?.trim_end().parse().ok()?;
    let mut parts = Vec::new();
    for _ in 0..count {
        line.clear();
        read.read_line(&mut line).await.ok()?;
        let len: usize = line.strip_prefix('$')?.trim_end().parse().ok()?;
        let mut part = vec![0; len + 2];
        read.read_exact(&mut part).await.ok()?;
        part.truncate(len);
        parts.push(part);
    }
    Some(parts)
}

impl Env {
    /// The services of this environment with a cache that stops at the first write, for one change that [`HeldCache::give_up`] gives up.
    pub async fn services_with_held_cache(&self) -> (Services, HeldCache) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let url = format!("redis://{}", listener.local_addr().expect("its address"));
        let held = HeldCache::default();
        let server = held.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(server.clone().serve(stream));
            }
        });
        let cache = Arc::new(Cache::new(&url, "headla:it:held:").patient());
        let outbox = Arc::new(JobOutbox::new(
            self.repos.outbox.clone(),
            self.mailer.clone(),
        ));
        let secrets = (SECRET.to_vec().into(), outbox as _, PUBLIC_URL.to_string());
        let network = (Arc::new(NoSource) as _, OutboundHosts::Every);
        let services = Services::new_with(self.repos.clone(), cache, secrets, network);
        (services, held)
    }

    /// `change` is given up when it is saved. The cache is cleared all the same, the other instances are told, and the services answer with
    /// permissions for which `new` is true, which the held cache cannot give while it keeps the old snapshot.
    pub async fn reaches_the_permissions<T: std::fmt::Debug>(
        &self,
        change: impl AsyncFnOnce(&Services) -> ApiResult<T>,
        new: impl Fn(&Access) -> bool,
    ) {
        let (services, cache) = self.services_with_held_cache().await;
        assert!(!new(&services.ctx.access().await.unwrap()));
        cache.give_up(change(&services)).await;
        let told = tokio::time::timeout(Duration::from_secs(20), cache.told()).await;
        assert!(told.is_ok(), "nobody is told of the new permissions");
        assert!(new(&services.ctx.access().await.unwrap()));
    }
}
