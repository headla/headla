//! The `items` feature: the content: lists of items and the item form. Its pages, its calls of the API and what only it needs live here;
//! another feature uses it only through the names this file exports.

pub mod api;
pub mod history;
mod known_rights;
mod labels;
pub mod pages;
mod panel;
pub mod routes;
pub mod versions;

pub use labels::register as register_labels;
pub use pages::item::part::{use_part, PartFields};
pub use panel::ItemAside;
pub use routes::Route;
