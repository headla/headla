//! What a served file holds (issue #289): the bytes of a resized copy, held, or the bytes kept in a [`Storage`], which are read a part at a time
//! while they are sent, so the memory one answer takes is a chunk, whatever the size of the file.

use super::storage::{part, Storage};
use super::unkept::Room;
use futures::stream::{self, BoxStream, StreamExt};
use headla_core::ApiError;
use std::sync::Arc;

/// The most bytes one chunk of an answer holds.
pub const CHUNK: u64 = 256 * 1024;

/// The bytes of an answer, a chunk at a time; an error ends it (the connection is closed, so a short answer is never taken for the whole).
pub type Chunks = BoxStream<'static, std::io::Result<Vec<u8>>>;

/// The bytes a file is sent with.
#[derive(Clone)]
pub enum Content {
    /// Bytes made for this answer, such as a resized copy of a picture.
    Held(Vec<u8>),
    /// The same, larger than a chunk: it takes room in memory until it is sent (`super::unkept`).
    Once(Arc<Once>),
    /// The `size` bytes a store keeps under `key`.
    Kept {
        storage: Arc<dyn Storage>,
        key: String,
        size: u64,
    },
    /// A resized copy that was not made: the request has these bytes already, so there is nothing to send.
    Unmade,
}

/// Bytes that no store keeps, with the room they take.
pub struct Once {
    bytes: Vec<u8>,
    _room: Room,
}

crate::opaque_debug!(Once);

impl Once {
    pub(super) fn new(bytes: Vec<u8>, room: Room) -> Once {
        Once { bytes, _room: room }
    }
}

impl std::fmt::Debug for Content {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Content::Held(_) => write!(f, "Held({} bytes)", self.size()),
            Content::Once(_) => write!(f, "Once({} bytes)", self.size()),
            Content::Kept { .. } => write!(f, "Kept({} bytes)", self.size()),
            Content::Unmade => write!(f, "Unmade"),
        }
    }
}

impl Content {
    /// The bytes that are in memory: none of a kept file or of a copy that was not made.
    fn in_memory(&self) -> &[u8] {
        match self {
            Content::Held(bytes) => bytes,
            Content::Once(once) => &once.bytes,
            Content::Kept { .. } | Content::Unmade => &[],
        }
    }

    /// How many bytes there are.
    pub fn size(&self) -> u64 {
        match self {
            Content::Kept { size, .. } => *size,
            _ => self.in_memory().len() as u64,
        }
    }

    /// `len` bytes from `start` on (fewer at the end), in chunks of at most [`CHUNK`] bytes. What is in memory stays there until the answer ends.
    pub fn read(self, start: u64, len: u64) -> Chunks {
        let end = start.saturating_add(len).min(self.size());
        if let Content::Kept { storage, key, .. } = self {
            return kept(storage, key, start, end);
        }
        let chunk = move |at| part(self.in_memory(), at, (end - at).min(CHUNK)).to_vec();
        let starts = (start..end).step_by(CHUNK as usize);
        stream::iter(starts.map(move |at| Ok(chunk(at)))).boxed()
    }
}

/// The error that ends an answer; what went wrong, with the store's own error when there is one, goes to the log only.
fn failed(why: &str, cause: Option<&ApiError>) -> std::io::Error {
    match cause {
        Some(e) => tracing::error!(why, error = %e, "a file could not be sent whole"),
        None => tracing::error!(why, "a file could not be sent whole"),
    }
    std::io::Error::other("the file store failed")
}

/// The bytes from `start` to `end` of what `storage` keeps under `key`, read one chunk at a time as the answer is sent.
fn kept(storage: Arc<dyn Storage>, key: String, start: u64, end: u64) -> Chunks {
    stream::try_unfold(start, move |at| {
        let (storage, key) = (storage.clone(), key.clone());
        async move {
            if at >= end {
                return Ok(None);
            }
            let read = storage.read_range(&key, at, (end - at).min(CHUNK)).await;
            match read.map_err(|e| failed("the store could not be read", Some(&e)))? {
                Some(bytes) if !bytes.is_empty() => {
                    let next = at + bytes.len() as u64;
                    Ok(Some((bytes, next)))
                }
                _ => Err(failed("the store holds fewer bytes than it said", None)),
            }
        }
    })
    .boxed()
}

#[cfg(test)]
#[path = "content_tests.rs"]
mod tests;
