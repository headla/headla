//! The `access` feature: roles and what they may do. Its pages, its calls of the API and what only it needs live here;
//! another feature uses it only through the names this file exports.

pub mod api;
mod called;
pub mod pages;
mod panel;
pub mod routes;

pub use called::{grant_title, role_called};
pub use panel::RolePanel;

pub use routes::Route;
