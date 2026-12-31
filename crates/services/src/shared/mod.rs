//! What every domain uses: the context of a service (cache, events, outbox, the snapshot of the schema), the
//! helpers of a CRUD service (permission checks, the activity log), what only an administrator changes, the clock, the check of an email
//! address, and the room and the slots that callers share.

pub mod address;
pub(crate) mod administrator;
pub(crate) mod by_key;
pub mod clock;
pub mod context;
pub mod crud;
pub(crate) mod notice;
pub mod request;
pub mod room;
pub(crate) mod saved;
pub mod slots;
pub mod wiring;
