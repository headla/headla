//! The `users` feature: people and the account of the person signed in. Its pages, its calls of the API and what only it needs live here;
//! another feature uses it only through the names this file exports.

pub mod api;
mod labels;
pub mod pages;
pub mod panel;
pub mod people;
pub mod picker;
pub mod routes;

pub use labels::register as register_labels;
pub use panel::UserAside;
pub use people::{address_of, called, known_name, name_of, UserName, UserToldApart};
pub use picker::UserPicker;
pub use routes::Route;
