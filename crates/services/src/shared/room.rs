//! A room in memory of a fixed size that many share and nobody can fill alone (issues #1489, #1612 and #1859; OWASP ASVS 5.0.0 V15.2.2): the
//! uploads that are being read have one (`crate::files`), and the other bodies of requests have two (`headla_api::http::holds`). Whoever finds
//! no room waits, and is refused when it waited too long.

use super::by_key::ByKey;
use headla_core::{address_key, ApiError, ApiResult, Caller};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{AcquireError, OwnedSemaphorePermit, Semaphore};

/// Whose share something counts in: the person's, the API token's, or that of a visitor's address (an IPv6 address by its network).
pub fn share_of(caller: &Caller) -> String {
    match (&caller.user, &caller.token) {
        (Some(user), _) => format!("user:{user}"),
        (None, Some(token)) => format!("token:{token}"),
        (None, None) => address_key(caller.ip.as_deref()),
    }
}

/// The room: a permit for each byte.
#[derive(Debug)]
pub struct Room {
    all: Arc<Semaphore>,
    /// The part of it that one holder can have, and that of each who holds some now.
    each: usize,
    pub(crate) holders: ByKey<Semaphore>,
    pub(crate) patience: Duration,
    /// What is said when there is no room.
    full: &'static str,
}

impl Room {
    /// A room of `size` bytes, of which one holder has `each` at most, and in which one waits for `patience`.
    pub fn new((size, each): (usize, usize), patience: Duration, full: &'static str) -> Room {
        Room {
            all: Arc::new(Semaphore::new(size)),
            each,
            holders: ByKey::default(),
            patience,
            full,
        }
    }

    /// Take room for so many bytes in the name of `who`, or say that the server is busy when there is none in time.
    pub async fn take(&self, who: &str, bytes: usize) -> ApiResult<Held> {
        let own = self.holders.of(who, || Semaphore::new(self.each));
        let (own, all) = taken((&own, &self.all), bytes, (self.patience, self.full)).await?;
        Ok(Held {
            own,
            all,
            patience: self.patience,
            full: self.full,
        })
    }

    /// The bytes that nobody holds.
    pub fn free(&self) -> usize {
        self.all.available_permits()
    }
}

/// What one holder has of the room. It is given back when this is dropped.
#[derive(Debug)]
pub struct Held {
    own: OwnedSemaphorePermit,
    all: OwnedSemaphorePermit,
    patience: Duration,
    full: &'static str,
}

impl Held {
    /// Take room for so many bytes more, with the same wait.
    pub async fn more(&mut self, bytes: usize) -> ApiResult<()> {
        let from = (self.own.semaphore(), self.all.semaphore());
        let (own, all) = taken(from, bytes, (self.patience, self.full)).await?;
        self.own.merge(own);
        self.all.merge(all);
        Ok(())
    }

    /// The bytes held.
    pub fn bytes(&self) -> usize {
        self.all.num_permits()
    }
}

/// Take so many bytes of both. The holder's own part comes first: one who has none left does not stand in the queue of the others.
async fn taken(
    (own, all): (&Arc<Semaphore>, &Arc<Semaphore>),
    bytes: usize,
    (patience, full): (Duration, &'static str),
) -> ApiResult<(OwnedSemaphorePermit, OwnedSemaphorePermit)> {
    let busy = || ApiError::Unavailable(full.into());
    let permits = u32::try_from(bytes).map_err(|_| busy())?;
    let both = async {
        let own = own.clone().acquire_many_owned(permits).await?;
        let all = all.clone().acquire_many_owned(permits).await?;
        Ok::<_, AcquireError>((own, all))
    };
    let taken = tokio::time::timeout(patience, both).await;
    taken.map_err(|_| busy())?.map_err(|_| busy())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closest tests: those of `files/intake_tests.rs`, where the bytes of an upload come in; none of them asks how many are held.
    #[tokio::test]
    async fn what_is_held_grows_with_more_and_is_given_back_at_the_end() {
        let room = Room::new((10, 6), Duration::from_millis(1), "full");
        let mut held = room.take("ip:1", 2).await.unwrap();
        assert_eq!((held.bytes(), room.free()), (2, 8));
        held.more(3).await.unwrap();
        assert_eq!((held.bytes(), room.free()), (5, 5));
        assert_eq!(held.more(2).await.unwrap_err().status(), 503, "its part");
        assert_eq!((held.bytes(), room.free()), (5, 5));
        drop(held);
        assert_eq!(room.free(), 10);
    }
}
