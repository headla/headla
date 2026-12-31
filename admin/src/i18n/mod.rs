//! What the admin writes in the reader's language: its text by key (`bundle`, `languages`, the `t!` macro, read from
//! `admin/locales/<tag>.ftl`; English is the source), dates and times (`dates`) and numbers (`numbers`).
//! Both take the [`FormatEnv`] (the language, the time zone of `zone` and "now"), which [`env`] looks up in the
//! platform layer once for a screen or a cell, so no formatter asks the browser itself. The pure parts
//! (reading a timestamp, the English form, a distance in words) are in `headla_core::time`.

pub mod bundle;
pub mod codes;
pub mod dates;
pub mod languages;
mod macros;
pub mod names;
pub mod numbers;
mod plural;
pub mod zone;

pub(crate) use macros::{key, key_prefix, t};

use dioxus::core::Runtime;
use dioxus::prelude::ReadableExt;
use dioxus::prelude::{GlobalSignal, Signal};
use headla_core::presentation::FormatEnv;
use std::cell::RefCell;

thread_local! {
    /// The language the admin is written in now (a tag of `languages`); English until it is set.
    static CURRENT: RefCell<String> = RefCell::new("en".to_string());
}

/// Counts the changes of the language. A component that writes a text reads it, so it is drawn again when the language changes,
/// even when its props did not change (a component with the same props is otherwise left as it is).
static CHANGES: GlobalSignal<u64> = Signal::global(|| 0);

/// Make the component being drawn depend on the language (outside a running screen, in a unit test, there is nothing to do).
fn follow_language() {
    if Runtime::try_current().is_some() {
        let _ = CHANGES.read();
    }
}

/// The language the admin is written in now.
pub fn language() -> String {
    CURRENT.with(|c| c.borrow().clone())
}

/// Write the admin in the language that best fits `wanted` (a tag of the browser or the account); the tag it settled on.
pub fn set_language(wanted: &str) -> String {
    let tag = languages::negotiate(wanted);
    let changed = CURRENT.with(|c| std::mem::replace(&mut *c.borrow_mut(), tag.clone()) != tag);
    if changed {
        redraw();
    }
    tag
}

/// Draw every screen again (the language or the time zone changed); nothing to do outside a running screen, in a unit test.
fn redraw() {
    if Runtime::try_current().is_some() {
        *CHANGES.write() += 1;
    }
}

/// The text of message `key` with its placeholders filled (what `t!` calls), in the language of the admin: the message of that
/// language, else the English one, else the key.
pub fn text(key: &str, args: &[(&str, &str)]) -> String {
    follow_language();
    let tag = language();
    let own = languages::catalogue(&tag).filter(|c| c.get(key).is_some());
    match own {
        Some(catalogue) => catalogue.format_in(&tag, key, args),
        None => bundle::english().format_in("en", key, args),
    }
}

/// Is the admin written from right to left now?
pub fn is_rtl() -> bool {
    languages::is_rtl(&language())
}

/// `text` set apart from the words around it (Unicode isolates, what `<bdi>` does in a page) in every language but English, so a name or an id in
/// Latin letters keeps its own direction and does not move the brackets and signs of an Arabic sentence (issues #1740
/// and #1324). Unchanged in English.
pub fn isolate(text: &str) -> String {
    if language() != "en" && !text.is_empty() {
        format!("\u{2068}{text}\u{2069}")
    } else {
        text.to_string()
    }
}

/// Several names as a list inside a sentence ("Title, Status"), each set apart as `isolate` does.
pub fn isolate_each<S: AsRef<str>>(names: &[S]) -> String {
    let each: Vec<String> = names.iter().map(|n| isolate(n.as_ref())).collect();
    each.join(", ")
}

/// What a key means to the reader: in a language written from right to left the left arrow goes forward and the right arrow back, as
/// WAI-ARIA asks of widgets that move sideways (a group of radio buttons, a calendar). Any other key is as it is.
pub fn arrow_for_reader(key: &str) -> String {
    match (key, is_rtl()) {
        ("ArrowLeft", true) => "ArrowRight".to_string(),
        ("ArrowRight", true) => "ArrowLeft".to_string(),
        _ => key.to_string(),
    }
}

/// The locale dates and numbers are written in: the browser's own when it speaks the language of the admin (`en-GB` stays `en-GB`),
/// else the language of the admin.
pub fn locale_for(admin: &str, browser: &str) -> String {
    let primary = |t: &str| {
        t.split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    };
    if primary(admin) == primary(browser) {
        browser.to_string()
    } else {
        admin.to_string()
    }
}

/// The environment of this reader: the language of the admin (so an Arabic admin writes Arabic dates and numbers) and the time zone
/// times are written in (`zone`: the person's, the project's or the browser's), and the current moment (outside the browser, in unit tests: English, UTC and a fixed day).
pub fn env() -> FormatEnv {
    if cfg!(target_arch = "wasm32") {
        FormatEnv {
            locale: locale_for(&language(), &crate::platform::locale::language("en-GB")),
            zone: crate::platform::time::zone_now(&zone::zone_name()),
            now: crate::platform::time::now(),
        }
    } else {
        FormatEnv::fixed()
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
