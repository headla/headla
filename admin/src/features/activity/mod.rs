//! The `activity` feature: the activity list. Its pages, its calls of the API and what only it needs live here;
//! another feature uses it only through the names this file exports.

pub mod api;
pub mod change;
mod labels;
pub mod pages;
pub mod routes;

pub use change::{who, Logged};
pub use labels::register as register_labels;
#[cfg(test)]
pub use labels::LABELS;
pub use pages::activity::{named_by, row_of, ActivityList};
pub use routes::Route;
