//! Where the bytes of the files are kept (issue #3): a trait with a driver for the local disk (`local`) and one in memory (the default of a
//! service that was not given another, and what tests use). Drivers know keys, not files: a key is the unguessable name the service made for the
//! bytes of one file, with `.` and a name for each transformed copy. An S3-compatible driver is one more implementation of [`Storage`].

use async_trait::async_trait;
use headla_core::*;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The most characters of a key.
pub const MOST_KEY: usize = 160;

/// Is this a key a driver may use: letters, digits, `-`, `_` and `.`, not starting with a dot (so never a path, never `..`)?
pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MOST_KEY
        && !key.starts_with('.')
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// A place that keeps bytes under keys.
#[async_trait]
pub trait Storage: Send + Sync {
    /// Keep the bytes under the key (a key that is kept already is replaced).
    async fn put(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()>;
    /// Keep the bytes under the key when it holds none: false when it holds some, which stay as they are (issue #1863). A store that can do both
    /// in one step does that instead, so of several writers at the same time one is told true.
    async fn put_new(&self, key: &str, bytes: Vec<u8>) -> ApiResult<bool> {
        if self.size(key).await?.is_some() {
            return Ok(false);
        }
        self.put(key, bytes).await.map(|()| true)
    }
    /// The bytes under the key, or None when there are none. More than `most` bytes are an error, and are not read: what [`size`](Storage::size)
    /// said before binds nothing, since the bytes may be replaced in between (issue #1839).
    async fn get(&self, key: &str, most: u64) -> ApiResult<Option<Vec<u8>>>;
    /// How many bytes are kept under the key, or None when there are none (issue #289).
    async fn size(&self, key: &str) -> ApiResult<Option<u64>>;
    /// At most `len` bytes from byte `start` on (fewer at the end of the bytes, none past it), or None when there are no bytes under the key.
    /// A file is sent this way, a part at a time, so a large one is never held whole (issue #289); an S3 driver passes the part on as `Range`.
    async fn read_range(&self, key: &str, start: u64, len: u64) -> ApiResult<Option<Vec<u8>>>;
    /// Forget the bytes under the key and under every key that is the key followed by `.` and more.
    async fn forget(&self, key: &str) -> ApiResult<()>;
    /// Every key that holds bytes (copies too), with how long ago it was written: what the sweep of bytes no file holds reads (issue #288).
    async fn keys(&self) -> ApiResult<Vec<Kept>>;
    /// Hand each key of [`keys`](Storage::keys) to `each`. A store that lists its keys in pages hands them over a page at a time instead, so the
    /// whole list is never in memory (issue #1985). An error may come after some keys: only without one were they all.
    async fn each_key(&self, each: &mut (dyn FnMut(Kept) + Send)) -> ApiResult<()> {
        self.keys().await?.into_iter().for_each(each);
        Ok(())
    }
    /// How many copies the key has: the keys that are the key followed by `.` and more (issue #1493). A store that can list by the start of a
    /// key does that instead.
    async fn copies(&self, key: &str) -> ApiResult<usize> {
        let dotted = format!("{key}.");
        let kept = self.keys().await?;
        Ok(kept.iter().filter(|k| k.key.starts_with(&dotted)).count())
    }
}

/// A key a driver holds bytes under, and how long ago they were written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub key: String,
    pub age: Duration,
}

/// Bytes kept in memory only.
#[derive(Default)]
pub struct Memory {
    held: Mutex<HashMap<String, (Vec<u8>, Instant)>>,
}

crate::opaque_debug!(Memory);

/// Refuse to read `size` bytes when at most `most` may be read (issue #1839).
pub(super) fn within(size: u64, most: u64) -> ApiResult<()> {
    if size <= most {
        return Ok(());
    }
    tracing::error!(
        size,
        most,
        "the file store holds more bytes under a key than may be read"
    );
    Err(ApiError::internal("the file store failed"))
}

fn poisoned<T>(_: T) -> ApiError {
    ApiError::internal("the file store is not available")
}

/// The bytes of `bytes` from `start` on, at most `len` of them: none past the end.
pub(super) fn part(bytes: &[u8], start: u64, len: u64) -> &[u8] {
    let from = usize::try_from(start)
        .unwrap_or(usize::MAX)
        .min(bytes.len());
    let to = usize::try_from(start.saturating_add(len))
        .unwrap_or(usize::MAX)
        .min(bytes.len());
    &bytes[from..to.max(from)]
}

#[async_trait]
impl Storage for Memory {
    async fn put(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        if !valid_key(key) {
            return Err(ApiError::internal("not a storage key"));
        }
        self.held
            .lock()
            .map_err(poisoned)?
            .insert(key.to_string(), (bytes, Instant::now()));
        Ok(())
    }

    async fn get(&self, key: &str, most: u64) -> ApiResult<Option<Vec<u8>>> {
        let held = self.held.lock().map_err(poisoned)?;
        let Some((bytes, _)) = held.get(key) else {
            return Ok(None);
        };
        within(bytes.len() as u64, most)?;
        Ok(Some(bytes.clone()))
    }

    async fn size(&self, key: &str) -> ApiResult<Option<u64>> {
        let held = self.held.lock().map_err(poisoned)?;
        Ok(held.get(key).map(|(bytes, _)| bytes.len() as u64))
    }

    async fn read_range(&self, key: &str, start: u64, len: u64) -> ApiResult<Option<Vec<u8>>> {
        let held = self.held.lock().map_err(poisoned)?;
        Ok(held
            .get(key)
            .map(|(bytes, _)| part(bytes, start, len).to_vec()))
    }

    async fn forget(&self, key: &str) -> ApiResult<()> {
        let dotted = format!("{key}.");
        self.held
            .lock()
            .map_err(poisoned)?
            .retain(|k, _| k != key && !k.starts_with(&dotted));
        Ok(())
    }

    async fn keys(&self) -> ApiResult<Vec<Kept>> {
        let held = self.held.lock().map_err(poisoned)?;
        Ok(held
            .iter()
            .map(|(key, (_, at))| Kept {
                key: key.clone(),
                age: at.elapsed(),
            })
            .collect())
    }
}

#[cfg(test)]
#[path = "storage_tests.rs"]
pub(crate) mod tests;
