//! The language of the admin on the page: the `lang` and `dir` of the root element (so a screen reader speaks it right, the browser
//! picks the fonts and the layout turns for a language written from right to left), the language of the browser, and a copy of the
//! choice in local storage that `theme-init.js` reads before the first paint (so the page never flashes the wrong direction).

#[cfg(target_arch = "wasm32")]
use super::storage;

/// The key of the copy of the language in local storage.
#[cfg(target_arch = "wasm32")]
pub const KEY: &str = "headla.language";
/// The key of the copy of its direction (`ltr` or `rtl`).
#[cfg(target_arch = "wasm32")]
pub const DIR_KEY: &str = "headla.language-dir";

/// The word of a direction for the `dir` attribute.
#[cfg(any(target_arch = "wasm32", test))]
pub fn dir_word(rtl: bool) -> &'static str {
    if rtl {
        "rtl"
    } else {
        "ltr"
    }
}

/// True when the page is written from right to left (the `dir` of the root element). Off the browser it is false.
pub fn is_rtl() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
            .and_then(|r| r.get_attribute("dir"))
            .is_some_and(|d| d == "rtl")
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

/// The language of the browser (`en` when it cannot be read).
pub fn browser() -> String {
    super::locale::language("en")
}

/// The language kept from the last visit, if any.
pub fn saved() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        storage::get(KEY).filter(|t| !t.is_empty())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// Put the language on the page and keep a copy for the next first paint.
pub fn apply(tag: &str, rtl: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (tag, rtl);
    #[cfg(target_arch = "wasm32")]
    set_page(tag, rtl);
}

#[cfg(target_arch = "wasm32")]
fn set_page(tag: &str, rtl: bool) {
    storage::set(KEY, tag);
    storage::set(DIR_KEY, dir_word(rtl));
    let root = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element());
    if let Some(root) = root {
        let _ = root.set_attribute("lang", tag);
        let _ = root.set_attribute("dir", dir_word(rtl));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_is_one_of_the_two_words_of_the_attribute() {
        assert_eq!(dir_word(true), "rtl");
        assert_eq!(dir_word(false), "ltr");
    }

    #[test]
    fn outside_the_browser_there_is_no_saved_language_and_the_browser_speaks_english() {
        assert_eq!(browser(), "en");
        assert_eq!(saved(), None);
    }
}
