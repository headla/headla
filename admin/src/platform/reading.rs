//! How the person likes to read, on the page: the size of the text and the font are two attributes of the root element
//! (`data-text-size`, `data-font`) the stylesheet selects on (`styles/base/reading.css`), and a copy in local storage that
//! `theme-init.js` reads before the first paint. The caller passes words that `headla-core` listed; nothing else is written.

use super::storage;
use super::theme::root;

/// The key of the copy in local storage.
pub const KEY: &str = "headla.reading";

/// Put the size and the font on the page.
pub fn apply(text_size: &str, font: &str) {
    let Some(el) = root() else { return };
    let _ = el.set_attribute("data-text-size", text_size);
    let _ = el.set_attribute("data-font", font);
}

/// Keep a copy for the next first paint (`{"text_size", "font"}` as JSON text).
pub fn remember(copy: &str) {
    storage::set(KEY, copy);
}
