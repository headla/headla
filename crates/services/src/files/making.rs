//! Each copy of a picture is made by one request at a time (issue #1191), whatever the size of the picture: two small ones may be resized at once
//! (`super::turns`), but never two for the same copy. The copies of a picture are counted the same way (`super::copies`).

use crate::shared::by_key::ByKey;
use std::sync::Arc;
use tokio::sync::Mutex as Waiting;

/// The copies that are being made, by their key. One that no request makes or waits for is forgotten when the next one is asked for.
#[derive(Default)]
pub(super) struct Making(ByKey<Waiting<()>>);

impl Making {
    /// The lock that every request for the copy `key` gets: one makes the copy while it holds it, the others wait for it. The work that makes the
    /// copy has to hold it: a request that is given up does not stop that work.
    pub(super) fn of(&self, key: &str) -> Arc<Waiting<()>> {
        self.0.of(key, Waiting::default)
    }
}

#[cfg(test)]
#[path = "making_tests.rs"]
mod tests;
