//! The entry point of the WebAssembly: the browser calls `start` when the module is loaded.

use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    dioxus::launch(crate::app::App);
}
