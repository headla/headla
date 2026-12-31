//! The messages for a call that has no answer to show, or none that can be read. What the browser or the reader says of it is technical and in
//! English, so it is set apart from the words of the message (issue #2001).

use crate::i18n::{isolate, t};
use std::fmt::Display;

/// The request did not reach the server, or its answer did not come back.
pub fn unreached(e: impl Display) -> String {
    t!("api-client-network-error", e = isolate(&e.to_string()))
}

/// The answer came, and it is not of the shape the caller asked for.
pub fn unreadable(e: impl Display) -> String {
    t!("api-answer-could-not-be-read", e = isolate(&e.to_string()))
}

/// The body of the request could not be written.
pub fn unwritten(e: impl Display) -> String {
    t!(
        "api-typed-request-could-not-be-written",
        e = isolate(&e.to_string())
    )
}

#[cfg(test)]
mod tests {
    // New: no test covers these messages; `mod_tests.rs` of `i18n` tests `isolate` on its own.
    use super::*;

    #[test]
    fn what_the_browser_says_is_set_apart_in_every_language_but_english() {
        let messages: [fn(&str) -> String; 3] =
            [|e| unreached(e), |e| unreadable(e), |e| unwritten(e)];
        for message in messages {
            let said = message("Failed to fetch");
            assert!(said.ends_with(": Failed to fetch"), "{said}");
            crate::i18n::set_language("ar");
            let said = message("Failed to fetch");
            crate::i18n::set_language("en");
            assert!(said.contains("\u{2068}Failed to fetch\u{2069}"), "{said}");
        }
    }
}
