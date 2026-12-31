//! The platform layer of the admin: the only place that calls the browser (`web_sys`, `js_sys`,
//! `wasm_bindgen`). Everything above it asks for what it needs in plain Rust types: scroll an element into
//! view, read a box, the language, the time, local storage, the clipboard, the history, key presses, the
//! keyboard focus, the HTML of an editable area. `crates/arch/tests/layers.rs` fails for a file outside
//! this folder that names `web_sys`, `js_sys` or `wasm_bindgen`.
//!
//! Outside the browser (unit tests) the functions answer with a fixed value or nothing, as the
//! code that was moved did.

pub mod arrive;
pub mod blob;
pub mod clipboard;
pub mod console;
pub mod dom;
pub mod download;
pub mod editing;
pub mod events;
pub mod fetch;
pub mod focus;
pub mod history;
pub mod invalid;
pub mod keys;
pub mod language;
pub mod links;
pub mod locale;
pub mod location;
pub mod measure;
pub mod media;
pub mod narrow;
pub mod pointer;
pub mod reading;
pub mod row_fit;
pub mod scroll;
pub mod sorting;
mod start;
pub mod storage;
pub mod text;
pub mod theme;
pub mod time;
pub mod tip_follow;
pub mod tip_pointer;
pub mod tip_target;
pub mod unload;
pub mod url;
pub mod watch;
