//! Calls to the Headla REST API: the client (the request, the problem answer, the errors). The calls of each
//! resource are in the feature that owns it (`features/<domain>/api`).

mod after_save;
pub mod binary;
mod client;
mod cookie_turn;
mod faults;
mod leaving;
pub mod pages;
pub mod panel_refusal;
pub mod parts;
mod refused;
mod renewal;
mod search;
mod transport;
pub mod typed;

pub use client::{enc, text};
#[cfg(test)]
pub use refused::FieldProblem;
pub use refused::Refused;
pub use renewal::{first_token, refuses_the_session};
pub use search::{day_hint, follow_chosen_language, search_param};
#[cfg(test)]
pub use transport::fake;
