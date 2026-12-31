//! The browser's developer console: where a failure the page does not show in full is written, for the person who looks into
//! it. Outside the browser (unit tests) nothing is written.

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(text: &str);
}

/// Write `text` to the console as an error. The text must hold no secret (no token, no password).
#[cfg(target_arch = "wasm32")]
pub fn error(text: &str) {
    console_error(text);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn error(text: &str) {
    let _ = text;
}

/// Write a failure of the part `what` (an id such as `role-panel`) to the console: `what: error`.
pub fn failed(what: &str, err: &str) {
    error(&format!("{what}: {err}"));
}
