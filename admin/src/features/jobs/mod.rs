//! The `jobs` feature: the background jobs. Its pages, its calls of the API and what only it needs live here;
//! another feature uses it only through the names this file exports.

pub mod api;
mod labels;
pub mod pages;
pub mod routes;

pub use labels::register as register_labels;
pub use routes::Route;
