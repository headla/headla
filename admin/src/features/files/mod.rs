//! The `files` feature (issue #3): the media library, and what the other features need to show a file (a picture fetched with the sign-in token).
//! Its page, its calls of the API and what only it needs live here; another feature uses it only through the names this file exports.

pub mod api;
pub mod image;
pub mod pages;
pub mod picker;
pub mod routes;
pub mod size;
pub mod upload;
pub mod views;

pub use image::AssetImage;
pub use picker::FilePicker;
pub use routes::Route;
