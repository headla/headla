//! Headla web admin: a Dioxus app compiled to WebAssembly and served by the
//! Headla server at `/admin`. It talks to the same REST API as any client.

mod api;
mod app;
mod components;
mod features;
mod i18n;
mod platform;
mod presentation;
mod router;
mod theme;
mod util;
