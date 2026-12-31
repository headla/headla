//! Putting the person's reading choice on the page (issue #269): the size of the text and the font. What the account holds is
//! checked against the words `headla-core` lists, so a word it does not know (an older or a newer server) reads as the default.
//! The choice is also kept in local storage for the next first paint (`assets/theme-init.js` reads it before the stylesheet).

use crate::platform::reading;
use headla_core::users::reading::{percent, Reading, FONTS};
use serde_json::json;

/// The reading choice the server holds for a person; a word that is not listed is the default.
pub fn reading_of(p: &headla_wire::users::Preferences) -> Reading {
    let default = Reading::default();
    Reading {
        text_size: if percent(&p.text_size).is_some() {
            p.text_size.clone()
        } else {
            default.text_size
        },
        font: if FONTS.contains(&p.font.as_str()) {
            p.font.clone()
        } else {
            default.font
        },
    }
}

/// The copy for the next first paint, as the text `theme-init.js` reads.
pub fn copy_of(r: &Reading) -> String {
    json!({ "text_size": r.text_size, "font": r.font }).to_string()
}

/// Show the reading choice on the page and keep the copy for the next first paint.
pub fn apply(r: &Reading) {
    reading::apply(&r.text_size, &r.font);
    reading::remember(&copy_of(r));
}

#[cfg(test)]
#[path = "reading_tests.rs"]
mod tests;
