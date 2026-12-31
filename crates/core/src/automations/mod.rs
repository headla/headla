//! Webhooks: "tell my site when content changes". A webhook has a name, an address, the collections and the events it listens to and an
//! on/off switch; on a matching item event Headla sends a signed `POST` through the background jobs (the model, the rules and the body
//! are here; the sending is `headla-services`, the signature `headla-net`). Only administrators manage them (`headla:webhooks`).

mod check;
mod model;
pub mod resources;

pub use check::*;
pub use model::*;

#[cfg(test)]
#[path = "automations_tests.rs"]
mod tests;
