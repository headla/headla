//! How many things of one kind one address may have open at once (issue #1859; OWASP ASVS 5.0.0 V15.2.2). Nobody waits for one: a request
//! that waited would be open too.

use super::by_key::ByKey;
use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// The slots, so many for each address. An address that holds none is forgotten.
#[derive(Debug)]
pub struct Slots {
    each: usize,
    taken: ByKey<Semaphore>,
}

/// One slot, free again when the last copy of this is dropped.
#[derive(Debug, Clone)]
pub struct Slot(Arc<OwnedSemaphorePermit>);

impl Slots {
    pub fn new(each: usize) -> Slots {
        let taken = ByKey::default();
        Slots { each, taken }
    }

    /// A slot for `who`, None when all of theirs are taken.
    pub fn take(&self, who: &str) -> Option<Slot> {
        let own = self.taken.of(who, || Semaphore::new(self.each));
        own.try_acquire_owned().ok().map(|p| Slot(Arc::new(p)))
    }
}

impl Slot {
    /// Is this the only copy that is left?
    pub fn is_last(&self) -> bool {
        Arc::strong_count(&self.0) == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closest test: `one_person_holds_a_half_of_the_room_and_the_others_still_upload` of `files/intake_tests.rs`, about bytes, for which one
    /// waits.
    #[test]
    fn an_address_has_its_own_slots_and_a_slot_is_free_after_its_last_copy() {
        let slots = Slots::new(2);
        let first = slots.take("ip:1").unwrap();
        let copy = first.clone();
        let second = slots.take("ip:1").unwrap();
        assert!(slots.take("ip:1").is_none());
        assert!(slots.take("ip:2").is_some(), "another address");
        assert_eq!((first.is_last(), second.is_last()), (false, true));
        drop(first);
        assert!(slots.take("ip:1").is_none(), "a copy is left");
        assert!(copy.is_last());
        drop(copy);
        assert!(slots.take("ip:1").is_some());
        assert_eq!(slots.taken.keys(), ["ip:1"], "the other one is forgotten");
    }
}
