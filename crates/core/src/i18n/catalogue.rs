//! One language's messages, read from its `.ftl` file: `key = text` lines, `#` comments and blank lines. The server's
//! messages are one line each, so nothing else of the Fluent syntax is read; a line that is not a message is left out
//! (the tests hold every file to every key of English, so a broken line shows as a missing message).

use std::collections::BTreeMap;

/// The messages of one language by key.
#[derive(Debug, Default)]
pub struct Catalogue {
    messages: BTreeMap<&'static str, &'static str>,
}

impl Catalogue {
    /// Read the text of a file.
    pub fn parse(text: &'static str) -> Catalogue {
        let messages = text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim(), value.trim()))
            .filter(|(key, _)| !key.is_empty() && !key.contains(' '))
            .collect();
        Catalogue { messages }
    }

    /// The text of a message, with its placeholders.
    pub fn get(&self, key: &str) -> Option<&'static str> {
        self.messages.get(key).copied()
    }

    /// Every key, in order.
    pub fn keys(&self) -> Vec<&'static str> {
        self.messages.keys().copied().collect()
    }
}

/// Closest test: `a_message_is_in_the_language_asked_for_and_english_otherwise` in `i18n_tests.rs`. It cannot be extended:
/// it reads the compiled-in language files, which hold no broken line, and this one needs a text with broken lines.
#[cfg(test)]
mod tests {
    use super::Catalogue;

    #[test]
    fn a_line_with_no_key_or_a_key_with_a_space_is_left_out() {
        let read = Catalogue::parse("# note = x\n= no key\ntwo words = x\nkept = yes\n");
        assert_eq!(read.keys(), vec!["kept"]);
        assert_eq!(read.get("kept"), Some("yes"));
    }
}
