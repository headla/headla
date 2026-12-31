//! The theme on the page: the attributes of the root element the stylesheet selects on (`data-theme`, `data-theme-choice`), the
//! colours of a custom theme as custom properties on the root, and the copy kept in local storage that `theme-init.js` reads
//! before the first paint. A name or a value that is not a token name or a colour is never written (a second line of defence:
//! the colours are made from validated hex by `headla-core`, which also says what a name and a value may be).

use super::storage;
use headla_core::users::theme::colour::{is_token_name, is_token_value};

/// The key of the copy in local storage.
pub const KEY: &str = "headla.theme";

#[cfg(target_arch = "wasm32")]
pub(super) fn root() -> Option<web_sys::HtmlElement> {
    use wasm_bindgen::JsCast;
    web_sys::window()?
        .document()?
        .document_element()?
        .dyn_into::<web_sys::HtmlElement>()
        .ok()
}

/// Outside the browser (unit tests) there is no page: nothing is put on it.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn root() -> Option<web_sys::HtmlElement> {
    None
}

/// Put a theme on the page: `choice` is the word the person chose (`system`, `light`, `dark`, `custom`), `theme` the one the
/// stylesheet selects (`system`, `light` or `dark`, the base of a custom theme) and `vars` the custom properties of a custom
/// theme. The custom properties of the theme before are removed first.
pub fn apply(choice: &str, theme: &str, vars: &[(String, String)]) {
    let Some(el) = root() else { return };
    let style = el.style();
    for old in el
        .get_attribute("data-theme-vars")
        .unwrap_or_default()
        .split(',')
        .filter(|n| is_token_name(n))
    {
        let _ = style.remove_property(old);
    }
    let _ = el.set_attribute("data-theme", theme);
    let _ = el.set_attribute("data-theme-choice", choice);
    let mut applied = vec![];
    for (name, value) in vars
        .iter()
        .filter(|(n, v)| is_token_name(n) && is_token_value(v))
    {
        let _ = style.set_property(name, value);
        applied.push(name.as_str());
    }
    let _ = el.set_attribute("data-theme-vars", &applied.join(","));
}

/// Is the page drawn in the dark theme now (whatever chose it: the person, or a dark system)? Read from the `--scheme` token.
pub fn is_dark() -> bool {
    let Some(el) = root() else { return false };
    web_sys::window()
        .and_then(|w| w.get_computed_style(&el).ok().flatten())
        .and_then(|style| style.get_property_value("--scheme").ok())
        .is_some_and(|v| v.trim() == "dark")
}

/// Keep a copy of the choice for the next first paint (`{"choice", "base", "vars"}` as JSON text).
pub fn remember(copy: &str) {
    storage::set(KEY, copy);
}
