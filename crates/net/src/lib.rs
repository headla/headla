//! Headla's outbound HTTPS, in one place: the [`Client`] every call to another machine goes through (the
//! breached-password check, the log export webhook, later sign-in providers and storage), the allow-list
//! of services that may be reached without encryption (`allow`), the look-up that never leads to an address Headla does not call
//! (`resolver`) and the HMAC signing of a delivery
//! (`sign`). Nothing else in Headla builds an HTTPS client.

pub mod allow;
pub mod client;
mod reading;
mod resolver;
pub mod sign;
pub mod sigv4;

pub use client::{Client, Response, SendError};
pub use http::{HeaderMap, StatusCode};
pub use reading::Reading;
pub use resolver::Lookup;
