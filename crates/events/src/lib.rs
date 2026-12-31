//! Headla's internal domain events. Services say what happened (`item.created`,
//! `user.updated`, …) after a change is committed; anything that wants to react
//! (a job handler that sends a webhook, say) subscribes. Publishing never waits
//! for a subscriber and never fails, so a service has no slow side effects.
//!
//! The bus lives in one process. A subscriber that has slow work to do turns the
//! event into a job (see `headla-jobs`), which is stored and runs on any instance.

mod bus;
mod event;

pub use bus::{EventBus, Subscription, CAPACITY};
pub use event::{names, Event};
