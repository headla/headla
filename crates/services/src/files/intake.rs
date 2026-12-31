//! The memory of the uploads that are being read (issue #1489; OWASP ASVS 5.0.0 V5.2.1, V15.2.2): all of them together hold at most four of the
//! largest files, whatever their number. An upload takes its [`Share`] as its bytes come in; one that finds no room waits, and is refused when it
//! waited too long. The uploads of one person hold a half of it at most (issue #1612), so somebody who opens many and sends nothing leaves room for
//! the others.

use crate::shared::room::{Held, Room};
use headla_core::files::Limits;
use headla_core::ApiResult;
use std::time::Duration;
use tokio::sync::Semaphore;

/// How many of the largest files fit at once.
const LARGEST_FILES: u64 = 4;

/// The least room there is, whatever the largest file.
const LEAST: u64 = 128 * 1024 * 1024;

/// The parts of the room, of which one person holds at most one. A half is room for a file of the largest size and more.
const PARTS: usize = 2;

/// How long an upload waits for room.
const PATIENCE: Duration = Duration::from_secs(5);

/// What an upload takes before its first byte is read: the bytes the connection and the reader of the form hold ahead of the file.
pub(super) const AHEAD: usize = 512 * 1024;

/// The fewest and the most bytes a share grows by at once, when a file needs no more.
const STEPS: (usize, usize) = (64 * 1024, 1024 * 1024 * 1024);

/// What is said of an upload that finds no room in time.
const FULL: &str = "Too many files are being uploaded. Try again in a moment.";

/// The room for uploads.
pub(super) struct Intake {
    room: Room,
}

/// The bytes that uploads within these limits may hold together.
fn budget(limits: &Limits) -> usize {
    let most = limits.max_bytes.saturating_mul(LARGEST_FILES).max(LEAST);
    usize::try_from(most).map_or(Semaphore::MAX_PERMITS, |m| m.min(Semaphore::MAX_PERMITS))
}

impl Intake {
    pub(super) fn new(limits: &Limits) -> Intake {
        let budget = budget(limits);
        Intake {
            room: Room::new((budget, budget / PARTS), PATIENCE, FULL),
        }
    }

    /// The share of an upload of `person` that begins.
    pub(super) async fn begin(&self, person: &str) -> ApiResult<Share> {
        let held = self.room.take(person, AHEAD).await?;
        Ok(Share { held })
    }
}

/// The memory for bytes that have room for `has` and need `needs` of the `most` they end with.
fn grown(has: usize, needs: usize, most: usize) -> usize {
    let step = (has / 2).clamp(STEPS.0, STEPS.1);
    has.saturating_add(step).min(most).max(needs)
}

/// The room one upload holds. It is given back when the share is dropped, so whoever holds the bytes holds the share too.
#[derive(Debug)]
pub struct Share {
    held: Held,
}

impl Share {
    /// Add `chunk` to `bytes`, which grow to `most` at the end: the room comes first, then the memory. The bytes get more memory than they need now,
    /// so a large file is not moved for every chunk, and all of it counts.
    pub async fn add(&mut self, bytes: &mut Vec<u8>, chunk: &[u8], most: u64) -> ApiResult<()> {
        let (has, needs) = (bytes.capacity(), bytes.len() + chunk.len());
        if needs > has {
            let grown = grown(has, needs, usize::try_from(most).unwrap_or(usize::MAX));
            self.held.more(grown - has).await?;
            bytes.reserve_exact(grown - bytes.len());
        }
        bytes.extend_from_slice(chunk);
        Ok(())
    }
}

#[cfg(test)]
#[path = "intake_tests.rs"]
mod tests;
