//! Tests of what a served file holds and how it is read out, a chunk at a time. A store of its own counts what is asked of it: no test of
//! `storage_tests.rs` can, as the memory store keeps whole files and cannot pretend to hold 200 MiB.

use super::*;
use crate::files::storage::{Kept, Memory};
use crate::files::unkept::Unkept;
use async_trait::async_trait;
use futures::StreamExt;
use headla_core::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// The byte at `at` of the pretended file.
fn byte(at: u64) -> u8 {
    (at % 251) as u8
}

/// A store that pretends to hold `size` bytes under every key and reads only what is asked: it counts whole reads and the largest part.
#[derive(Default)]
struct Pretended {
    size: u64,
    /// Bytes it really has: fewer than it says, when not zero.
    really: u64,
    /// Every read fails, with an error of the store's own.
    broken: bool,
    wholes: AtomicU64,
    largest: AtomicU64,
}

#[async_trait]
impl Storage for Pretended {
    async fn put(&self, _: &str, _: Vec<u8>) -> ApiResult<()> {
        Ok(())
    }
    async fn get(&self, _: &str, _: u64) -> ApiResult<Option<Vec<u8>>> {
        self.wholes.fetch_add(1, Ordering::SeqCst);
        Ok(None)
    }
    async fn size(&self, _: &str) -> ApiResult<Option<u64>> {
        Ok(Some(self.size))
    }
    async fn read_range(&self, _: &str, start: u64, len: u64) -> ApiResult<Option<Vec<u8>>> {
        self.largest.fetch_max(len, Ordering::SeqCst);
        if self.broken {
            return Err(ApiError::internal("disk 3 is not mounted"));
        }
        let end = start.saturating_add(len).min(match self.really {
            0 => self.size,
            really => really,
        });
        Ok(Some((start..end.max(start)).map(byte).collect()))
    }
    async fn forget(&self, _: &str) -> ApiResult<()> {
        Ok(())
    }
    async fn keys(&self) -> ApiResult<Vec<Kept>> {
        Ok(vec![])
    }
}

fn kept(store: &Arc<Pretended>) -> Content {
    Content::Kept {
        storage: store.clone(),
        key: "k".into(),
        size: store.size,
    }
}

/// Every chunk of `chunks`: their sizes, and the bytes when `keep` (else none).
async fn drain(mut chunks: Chunks, keep: bool) -> (Vec<usize>, Vec<u8>, bool) {
    let (mut sizes, mut bytes, mut failed) = (vec![], vec![], false);
    while let Some(chunk) = chunks.next().await {
        // Far more chunks than any answer here has (200 MiB is 800): an answer that never ends fails at once instead of hanging the run.
        if sizes.len() > 2_000 {
            return (sizes, bytes, true);
        }
        match chunk {
            Ok(c) => {
                sizes.push(c.len());
                if keep {
                    bytes.extend_from_slice(&c);
                }
            }
            Err(_) => failed = true,
        }
    }
    (sizes, bytes, failed)
}

#[tokio::test]
async fn a_file_of_200_mib_is_sent_a_chunk_at_a_time_and_never_read_whole() {
    let store = Arc::new(Pretended {
        size: 200 * 1024 * 1024,
        ..Pretended::default()
    });
    let content = kept(&store);
    assert_eq!(content.size(), store.size);
    let (sizes, _, failed) = drain(content.clone().read(0, store.size), false).await;
    assert!(!failed);
    assert_eq!(sizes.iter().map(|s| *s as u64).sum::<u64>(), store.size);
    assert!(
        sizes.iter().all(|s| *s as u64 <= CHUNK),
        "no chunk is larger than CHUNK"
    );
    assert_eq!(
        store.wholes.load(Ordering::SeqCst),
        0,
        "the file is never read whole"
    );
    assert_eq!(store.largest.load(Ordering::SeqCst), CHUNK);
    let seek = 150 * 1024 * 1024 + 7;
    let (_, bytes, _) = drain(content.clone().read(seek, 600_000), true).await;
    assert_eq!(
        bytes,
        (seek..seek + 600_000).map(byte).collect::<Vec<u8>>(),
        "a part far into the file"
    );
    let (_, tail, _) = drain(content.read(store.size - 3, 10), true).await;
    assert_eq!(tail.len(), 3, "a part that runs past the end stops at it");
}

#[tokio::test]
async fn a_store_with_fewer_bytes_than_it_said_ends_the_answer_with_an_error() {
    let store = Arc::new(Pretended {
        size: 1000,
        really: 400,
        ..Pretended::default()
    });
    let (sizes, _, failed) = drain(kept(&store).read(0, 1000), false).await;
    assert_eq!(
        (sizes, failed),
        (vec![400], true),
        "a short answer is never taken for the whole file"
    );
    let gone = Content::Kept {
        storage: Arc::new(Memory::default()),
        key: "gone".into(),
        size: 5,
    };
    assert!(
        drain(gone.read(0, 5), false).await.2,
        "bytes forgotten while they are sent"
    );
    let broken = Arc::new(Pretended {
        size: 10,
        broken: true,
        ..Pretended::default()
    });
    let (logged, guard) = crate::testing::logs::capture_lines();
    assert!(drain(kept(&broken).read(0, 10), false).await.2);
    drop(guard);
    let lines = crate::testing::logs::names(&logged);
    assert!(
        lines.iter().any(|l| l.contains("disk 3 is not mounted")),
        "the log tells what the store said: {lines:?}"
    );
}

#[tokio::test]
async fn held_bytes_are_read_in_parts_too() {
    let bytes: Vec<u8> = (0..600_000u64).map(byte).collect();
    let content = Content::Held(bytes.clone());
    assert_eq!(content.size(), 600_000);
    assert_eq!(
        format!("{content:?}"),
        "Held(600000 bytes)",
        "never the bytes"
    );
    let pretended = Arc::new(Pretended {
        size: 42,
        ..Pretended::default()
    });
    assert_eq!(format!("{:?}", kept(&pretended)), "Kept(42 bytes)");
    let (sizes, all, _) = drain(content.clone().read(0, 600_000), true).await;
    assert_eq!(
        (sizes.len(), all),
        (3, bytes.clone()),
        "three chunks of at most CHUNK"
    );
    let (_, middle, _) = drain(content.clone().read(10, 5), true).await;
    assert_eq!(middle, bytes[10..15]);
    assert!(
        drain(content.read(700_000, 5), true).await.1.is_empty(),
        "nothing past the end"
    );
    assert_eq!(format!("{:?}", Content::Unmade), "Unmade");
    assert_eq!(Content::Unmade.size(), 0);
}

/// Issue #1579: a codec writes into a buffer that grows, up to twice as large as what it wrote; the room counts what is held. Extends no test: the
/// closest, `held_bytes_are_read_in_parts_too`, makes its content by hand.
#[test]
fn a_copy_that_is_not_kept_holds_no_more_memory_than_its_bytes() {
    let room = Unkept::new(4 * CHUNK);
    for len in [100, CHUNK as usize + 1] {
        let mut grown = Vec::with_capacity(2 * len);
        grown.resize(len, 7);
        let held = match room.content(grown, "a").unwrap() {
            Content::Once(once) => once.bytes.capacity(),
            Content::Held(bytes) => bytes.capacity(),
            other => panic!("{other:?}"),
        };
        assert_eq!(held, len);
    }
}
