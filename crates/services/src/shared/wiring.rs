//! Services that `lib.rs` does not name (issue #297). Every field of [`Services`] is a line in `lib.rs`, so two branches that
//! each add a service there conflicted. A new service implements [`Wired`] in its own domain folder instead, and the code that
//! uses it asks `services.get::<TheService>()`: the first call builds it from the [`Wiring`] (the context, the repositories,
//! the keys and the other services), later calls get the same one, and so do calls that arrive while it is built. No list,
//! field or `pub use` in `lib.rs` is edited.
//!
//! Two services must not ask for each other while they are built (each would wait for the other without end).

use super::context::Context;
use crate::Services;
use headla_db::Repositories;
use headla_secrets::Keyring;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

#[cfg(test)]
#[path = "wiring_tests.rs"]
mod tests;

/// A service that `lib.rs` does not name: it is built from what every service is built from.
pub trait Wired: Send + Sync + 'static {
    /// Build the service.
    fn wire(with: &Wiring<'_>) -> Self;
}

/// What a service is built from: the same context, repositories and keys as every service, and the other services.
pub struct Wiring<'a> {
    pub ctx: &'a Arc<Context>,
    pub repos: &'a Repositories,
    pub keys: &'a Keyring,
    pub services: &'a Services,
}

/// Names the type and nothing else: the keys are secrets (issue #91).
impl std::fmt::Debug for Wiring<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wiring").finish_non_exhaustive()
    }
}

/// The place of one service: empty until the first request builds it, then the same service for every request.
type Slot<T> = Arc<OnceLock<Arc<T>>>;

/// The slots of the services asked for so far, by the type of the service (the value under `T` is a `Slot<T>`).
#[derive(Default)]
pub(crate) struct Built(Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>);

impl Built {
    /// The slot of `T`. The lock of the map is held only to find it, never while a service is built.
    fn slot<T: Wired>(&self) -> Slot<T> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let slot = map
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Slot::<T>::default());
        // The key is the type, so the slot under it is always one of `T`.
        slot.clone().downcast().unwrap_or_default()
    }
}

impl Services {
    /// The service `T`, built once, the first time it is asked for. Requests that arrive while it is built wait for it; other
    /// services stay available, so it may ask for another one while it is built.
    pub fn get<T: Wired>(&self) -> Arc<T> {
        let build = || {
            Arc::new(T::wire(&Wiring {
                ctx: &self.ctx,
                repos: &self.repos,
                keys: &self.keys,
                services: self,
            }))
        };
        self.built.slot::<T>().get_or_init(build).clone()
    }
}
