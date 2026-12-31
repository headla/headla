//! How many pictures are resized at once (issue #1072): the pixels of all of them together never pass [`MOST_PIXELS`], so the memory they take has
//! one bound, whatever the sizes of the pictures. Small ones are resized [`RESIZES_AT_ONCE`] at a time; a photo of more than half the limit
//! has the server's turn for itself, and the next one waits.

use super::codecs::MOST_PIXELS;
use headla_core::{ApiError, ApiResult};
use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How many pictures are resized at once at most (resizing is the one costly thing a request can ask for).
const RESIZES_AT_ONCE: u32 = 2;

/// The turns: a permit for each pixel that may be held at once.
pub(super) struct Turns(Arc<Semaphore>);

/// The pixels a picture of this size takes of the limit: at least a half (so no more than two run), at most all. One whose size is not known takes all.
fn share(size: Option<(u32, u32)>) -> u32 {
    let pixels = size.map_or(MOST_PIXELS, |(w, h)| w.saturating_mul(h));
    pixels.clamp(MOST_PIXELS / RESIZES_AT_ONCE, MOST_PIXELS)
}

impl Turns {
    pub(super) fn new() -> Turns {
        Turns(Arc::new(Semaphore::new(MOST_PIXELS as usize)))
    }

    /// Wait for the turn of a picture of this size. It ends when the answer is dropped, so the work on the pixels has to hold it: a request that is
    /// given up does not stop that work.
    pub(super) async fn take(&self, size: Option<(u32, u32)>) -> ApiResult<OwnedSemaphorePermit> {
        let turn = self.0.clone().acquire_many_owned(share(size)).await;
        turn.map_err(|_| ApiError::internal("resizing stopped"))
    }

    /// Is no picture being resized?
    #[cfg(test)]
    pub(super) fn idle(&self) -> bool {
        self.0.available_permits() == MOST_PIXELS as usize
    }

    /// Is every turn taken?
    #[cfg(test)]
    pub(super) fn full(&self) -> bool {
        self.0.available_permits() == 0
    }
}

#[cfg(test)]
#[path = "turns_tests.rs"]
mod tests;
