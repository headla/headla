//! One thing for each key, shared by everyone who asks for that key at the same time: the lock of a copy that is being made
//! (`crate::files`), the part of a room that one caller may hold (`super::room`), the open requests of an address (`super::slots`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// The things in use, by their key. One that nobody holds is forgotten when the next one is asked for, so the map never grows with the keys.
#[derive(Debug)]
pub(crate) struct ByKey<T>(Mutex<HashMap<String, Weak<T>>>);

impl<T> Default for ByKey<T> {
    fn default() -> ByKey<T> {
        ByKey(Mutex::default())
    }
}

impl<T> ByKey<T> {
    /// The thing of `key`: the one in use, else a `new` one. The lock of the map is held only to find it.
    pub(crate) fn of(&self, key: &str, new: impl FnOnce() -> T) -> Arc<T> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        map.retain(|_, one| one.strong_count() > 0);
        let known = map.get(key).and_then(Weak::upgrade);
        known.unwrap_or_else(|| {
            let one = Arc::new(new());
            map.insert(key.to_string(), Arc::downgrade(&one));
            one
        })
    }

    /// The keys that are remembered, in order.
    #[cfg(test)]
    pub(crate) fn keys(&self) -> Vec<String> {
        let map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut keys: Vec<String> = map.keys().cloned().collect();
        keys.sort();
        keys
    }
}
