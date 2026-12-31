//! How many resized copies a picture keeps (issue #1493): at most [`MOST_COPIES`], so nobody fills the store by asking for one size after the other.
//! A further copy is made and sent, and not kept.

use super::making::Making;
use super::storage::Storage;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The most copies kept of one picture.
const MOST_COPIES: usize = 50;

/// How long a count is remembered after the last copy it let in. It is longer than one write to a store may take (a minute, `super::s3`), so a copy
/// that is still being written is never missed by the next count.
const LIFE: Duration = Duration::from_secs(120);

/// The copies of one picture, counted.
struct Known {
    count: usize,
    until: Instant,
}

/// The counts of the pictures whose copies were made lately, by the key of the picture.
pub(super) struct Copies {
    most: usize,
    known: Mutex<HashMap<String, Known>>,
    /// The pictures whose copies are being counted: one request counts them, the others that need the same count wait for it.
    counting: Making,
}

impl Default for Copies {
    fn default() -> Copies {
        Copies::new(MOST_COPIES)
    }
}

impl Copies {
    pub(super) fn new(most: usize) -> Copies {
        let (known, counting) = (Mutex::default(), Making::default());
        Copies {
            most,
            known,
            counting,
        }
    }

    /// May one more copy of the picture under `key` be kept? A yes counts as a kept copy at once, before it is written, so two requests never take
    /// the same place and a request that is given up while it writes is counted. A store that cannot count its copies gets no more of them.
    /// `now` is the clock: it is read when the count is known, because a store may take minutes to list.
    pub(super) async fn room(
        &self,
        storage: &dyn Storage,
        key: &str,
        now: impl Fn() -> Instant,
    ) -> bool {
        self.place(storage, key, now, true).await
    }

    /// Has the picture under `key` no place left? Asked before a copy is made; nothing is taken.
    pub(super) async fn full(
        &self,
        storage: &dyn Storage,
        key: &str,
        now: impl Fn() -> Instant,
    ) -> bool {
        !self.place(storage, key, now, false).await
    }

    /// Is there a place for one more copy? It is taken when `take` says so. While the store lists, only requests for the same picture wait.
    async fn place(
        &self,
        storage: &dyn Storage,
        key: &str,
        now: impl Fn() -> Instant,
        take: bool,
    ) -> bool {
        if let Some(place) = self.remembered(key, now(), take) {
            return place;
        }
        let _alone = self.counting.of(key).lock_owned().await;
        if let Some(place) = self.remembered(key, now(), take) {
            return place;
        }
        let Ok(count) = storage.copies(key).await else {
            return false;
        };
        let now = now();
        let until = now + LIFE;
        let one = Known { count, until };
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.insert(key.to_string(), one);
        drop(known);
        self.remembered(key, now, take).is_some_and(|place| place)
    }

    /// The same, from the count that is remembered; None when there is none.
    fn remembered(&self, key: &str, now: Instant, take: bool) -> Option<bool> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.retain(|_, one| now < one.until);
        let one = known.get_mut(key)?;
        let place = one.count < self.most;
        if place && take {
            one.count += 1;
            one.until = now + LIFE;
        }
        Some(place)
    }
}

#[cfg(test)]
#[path = "copies_tests.rs"]
mod tests;
