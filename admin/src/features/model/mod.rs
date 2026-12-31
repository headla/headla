//! The `model` feature: the data model: collections, fields and how they look. Its pages, its calls of the API and what only it needs live here;
//! another feature uses it only through the names this file exports.

pub mod api;
pub mod id_types;
pub mod pages;
pub mod panel;
mod reserved;
pub mod routes;

pub use pages::model::presentation::sample::form_text;
pub use panel::CollectionAside;
pub use reserved::ReservedKey;
pub use routes::Route;
