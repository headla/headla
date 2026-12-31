//! The words for codes the server stores and the admin shows (`select`, `suspended`): a code with a message `code-<code>` in
//! the catalogue is written in the language of the admin; any other code is shown as its words in Title Case, as it always was.
//! A choice of a person's own field is user data and never goes through here: its words are `FieldInfo::value_text`.

use super::{bundle, key, text};

/// The codes that have a message. The macro marks each key as used for `crates/arch/tests/messages.rs`.
pub const KNOWN: [&str; 12] = [
    key!("code-select"),
    key!("code-insert"),
    key!("code-update"),
    key!("code-delete"),
    key!("code-active"),
    key!("code-suspended"),
    key!("code-archived"),
    // The values Headla fills in itself (`AUTO_KINDS`), as the data model page lists them (issue #341).
    key!("code-date-created"),
    key!("code-date-updated"),
    key!("code-user-created"),
    key!("code-user-updated"),
    key!("code-uuid"),
];

/// The words of `code` in the language of the admin.
pub fn label(code: &str) -> String {
    let key = format!("code-{code}");
    if KNOWN.contains(&key.as_str()) && bundle::english().get(&key).is_some() {
        text(&key, &[])
    } else {
        headla_core::title_case(code)
    }
}

#[cfg(test)]
#[path = "codes_tests.rs"]
mod tests;
