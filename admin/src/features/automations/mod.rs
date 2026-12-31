//! The `automations` feature: what Headla does when content changes. For now: webhooks. Its pages, its calls of the API and what
//! only it needs live here; another feature uses it only through the names this file exports.

pub mod api;
mod form;
pub mod pages;
pub mod routes;

pub use form::events_text;
pub use routes::Route;
