//! The `search` feature (issue #29): the global search of every collection the person may read, opened with Ctrl+K (⌘K on a Mac) or the
//! search button of the header, and its page of all results. Its calls of the API and what only it needs live here; another feature uses it
//! only through the names this file exports.

pub mod api;
mod components;
mod logic;
pub mod pages;
pub mod routes;

pub use components::launcher::Launcher;
pub use routes::Route;
