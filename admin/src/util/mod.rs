//! Small helpers that need no browser and no UI: new element ids, the classes of a field's box and the late write of a signal.

pub mod late;
pub mod option_label;
pub mod options;
#[cfg(test)]
pub mod source_blocks;

use std::sync::atomic::{AtomicU32, Ordering};

/// A new id for an element that was given none (`select-3`).
pub fn unique_id(prefix: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    format!("{prefix}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// The classes of the box around a field: `base`, plus a word for each state it is in.
pub fn box_class(base: &str, invalid: bool, disabled: bool, readonly: bool) -> String {
    let state = if invalid {
        " invalid"
    } else if disabled {
        " disabled"
    } else if readonly {
        " readonly"
    } else {
        ""
    };
    format!("{}{state}", base.trim())
}

/// The text as a finished sentence, so another one can follow it: a full stop is added when it ends with no mark of its own.
pub fn ended(text: &str) -> String {
    let text = text.trim();
    match text.ends_with(['.', '!', '?', '…', '؟', ':']) {
        true => text.to_string(),
        false => format!("{text}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `lock::tests::a_write_only_field_keeps_its_own_help_and_a_box_that_is_no_text_box_says_it_too`; it cannot be extended
    // because it is about the help of a field, and the marks and spaces are the rule of this function (issue #1698).
    #[test]
    fn a_text_ends_as_a_sentence_with_one_mark() {
        for (text, want) in [
            ("Down", "Down."),
            (" Down. ", "Down."),
            ("Why?", "Why?"),
            ("لماذا؟", "لماذا؟"),
        ] {
            assert_eq!(ended(text), want);
        }
    }

    #[test]
    fn every_id_is_new_and_starts_with_its_prefix() {
        let (a, b) = (unique_id("select"), unique_id("select"));
        assert!(a.starts_with("select-") && b.starts_with("select-"));
        assert_ne!(a, b);
    }

    #[test]
    fn the_box_has_a_word_for_the_state_it_is_in() {
        assert_eq!(box_class("field-box ", false, false, false), "field-box");
        assert_eq!(
            box_class("field-box", true, true, true),
            "field-box invalid"
        );
        assert_eq!(
            box_class("field-box", false, true, true),
            "field-box disabled"
        );
        assert_eq!(
            box_class("field-box", false, false, true),
            "field-box readonly"
        );
    }
}
