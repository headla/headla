//! The `settings` feature: the project settings. Its pages, its calls of the API and what only it needs live here;
//! another feature uses it only through the names this file exports.

pub mod api;
mod labels;
pub mod pages;
mod panel;
pub mod routes;

pub use labels::register as register_labels;
pub use panel::SettingsPanel;
pub use routes::Route;
