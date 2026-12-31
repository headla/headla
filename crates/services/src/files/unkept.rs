//! The memory of copies that are sent and not kept (issue #1493). A kept copy is read from the store a chunk at a time while it is sent; one that is not
//! kept stays in memory until its last byte is sent, so readers who are slow on purpose could pile them up. All of them together hold at most
//! [`MOST_BYTES`], and those of one caller a quarter of it (issue #1579), so one slow reader leaves room for the others.

use super::content::{Content, Once, CHUNK};
use headla_core::{ApiError, ApiResult};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// The most bytes of copies held at once: enough for the largest one (52 million pixels of four bytes, `super::codecs::MOST_PIXELS`).
pub(super) const MOST_BYTES: u64 = 256 * 1024 * 1024;

/// One caller holds at most the whole room divided by this.
const CALLERS: u64 = 4;

/// The bytes held now, by caller; one who holds nothing is not in it.
type Held = Arc<Mutex<HashMap<String, u64>>>;

/// The room for these copies.
pub(super) struct Unkept {
    most: u64,
    held: Held,
}

/// The room one copy takes, free again when this is dropped.
pub(super) struct Room {
    held: Held,
    who: String,
    bytes: u64,
}

impl Drop for Room {
    fn drop(&mut self) {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(own) = held.get_mut(&self.who) {
            *own -= self.bytes;
        }
        held.retain(|_, own| *own > 0);
    }
}

impl Default for Unkept {
    fn default() -> Unkept {
        Unkept::new(MOST_BYTES)
    }
}

/// What a caller is told whose copy finds no room.
pub(super) const NO_ROOM: &str = "Too many large pictures are being sent. Try again in a moment.";

impl Unkept {
    pub(super) fn new(most: u64) -> Unkept {
        let held = Held::default();
        Unkept { most, held }
    }

    /// Is there room for `bytes` more of `who`, beside what is held? A caller who holds nothing may pass the share with one copy, and one
    /// larger than all the room takes all of it, so it is sent alone: no copy is refused for ever.
    fn allows(&self, held: &HashMap<String, u64>, who: &str, bytes: u64) -> bool {
        let own = held.get(who).copied().unwrap_or(0);
        let all: u64 = held.values().sum();
        let share = own == 0 || own + bytes <= self.most / CALLERS;
        share && all + bytes.min(self.most) <= self.most
    }

    /// Could a copy of about `bytes` be sent to `who` now? Asked before the copy is made.
    pub(super) fn fits(&self, who: &str, bytes: u64) -> bool {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        bytes <= CHUNK || self.allows(&held, who, bytes)
    }

    /// The answer that sends `bytes` to `who`. One of more than a chunk takes room until it is sent or given up, and is refused when there is
    /// none: a request that waited would hold its bytes meanwhile.
    pub(super) fn content(&self, mut bytes: Vec<u8>, who: &str) -> ApiResult<Content> {
        // A codec writes into a buffer that grows, up to twice as large as what it wrote: the rest is given back.
        bytes.shrink_to_fit();
        let len = bytes.len() as u64;
        if len <= CHUNK {
            return Ok(Content::Held(bytes));
        }
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.allows(&held, who, len) {
            return Err(ApiError::Unavailable(NO_ROOM.into()));
        }
        let (who, taken) = (who.to_string(), len.min(self.most));
        *held.entry(who.clone()).or_default() += taken;
        let room = Room {
            held: self.held.clone(),
            who,
            bytes: taken,
        };
        Ok(Content::Once(Arc::new(Once::new(bytes, room))))
    }
}

#[cfg(test)]
#[path = "unkept_tests.rs"]
mod tests;
