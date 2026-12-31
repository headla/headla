//! A file store for the tests of issue #289: the memory store, but two keys hold 200 MiB that are made when they are read, so no test holds
//! them. The key in `huge` holds counting bytes; the key in `broken` holds the start of a JPEG and then zeros (a JPEG with no frame).
//! Whole reads, the largest part and every byte read from those keys are counted.

use async_trait::async_trait;
use headla::libs::core::ApiResult;
use headla_services::files::storage::{Kept, Memory, Storage};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// The size of each pretended file.
pub const HUGE: u64 = 200 * 1024 * 1024;

/// The byte at `at` of the counting file.
pub fn byte(at: u64) -> u8 {
    (at % 251) as u8
}

/// The byte at `at` of the broken JPEG: `FF D8 FF`, then zeros.
pub fn broken_jpeg(at: u64) -> u8 {
    let start = [0xFF, 0xD8, 0xFF];
    usize::try_from(at)
        .ok()
        .and_then(|i| start.get(i).copied())
        .unwrap_or(0)
}

#[derive(Default)]
pub struct Pretending {
    pub inner: Memory,
    pub huge: Mutex<String>,
    pub broken: Mutex<String>,
    pub wholes: AtomicU64,
    pub largest: AtomicU64,
    /// Bytes read from the pretended keys since this was last set to 0.
    pub read: AtomicU64,
}

impl Pretending {
    /// The bytes of `key` when it is pretended.
    fn pretended(&self, key: &str) -> Option<fn(u64) -> u8> {
        let is = |m: &Mutex<String>| m.lock().is_ok_and(|k| *k == key);
        match (is(&self.huge), is(&self.broken)) {
            (true, _) => Some(byte),
            (_, true) => Some(broken_jpeg),
            _ => None,
        }
    }
}

#[async_trait]
impl Storage for Pretending {
    async fn put(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        self.inner.put(key, bytes).await
    }
    async fn get(&self, key: &str, most: u64) -> ApiResult<Option<Vec<u8>>> {
        let counted = self.pretended(key).is_some();
        self.wholes.fetch_add(u64::from(counted), Ordering::SeqCst);
        self.inner.get(key, most).await
    }
    async fn size(&self, key: &str) -> ApiResult<Option<u64>> {
        match self.pretended(key) {
            Some(_) => Ok(Some(HUGE)),
            None => self.inner.size(key).await,
        }
    }
    async fn read_range(&self, key: &str, start: u64, len: u64) -> ApiResult<Option<Vec<u8>>> {
        let Some(bytes) = self.pretended(key) else {
            return self.inner.read_range(key, start, len).await;
        };
        self.largest.fetch_max(len, Ordering::SeqCst);
        let end = start.saturating_add(len).min(HUGE).max(start);
        self.read.fetch_add(end - start, Ordering::SeqCst);
        Ok(Some((start..end).map(bytes).collect()))
    }
    async fn forget(&self, key: &str) -> ApiResult<()> {
        self.inner.forget(key).await
    }
    async fn keys(&self) -> ApiResult<Vec<Kept>> {
        self.inner.keys().await
    }
}
