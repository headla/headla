//! The `t!` macro: the text of a message of the catalogue. `t!("auth-login-title")` is the text,
//! `t!("access-note-fields", n = count)` fills the `{ $n }` placeholder. All visible text of
//! the admin goes through it; `crates/arch/tests/messages.rs` checks that every key used is in
//! `admin/locales/en.ftl` and every key of the file is used.

/// The text of a message of the catalogue, with its placeholders filled (`name = value`, any value that
/// can be shown).
macro_rules! t {
    ($key:literal) => {
        $crate::i18n::text($key, &[])
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::text($key, &[$((stringify!($name), &$value.to_string())),+])
    };
}

/// A message key that is not shown here but looked up later (a key in a table of labels, the name of a language): the macro is
/// the key itself, and it is what tells `crates/arch/tests/messages.rs` that the key is used.
macro_rules! key {
    ($key:literal) => {
        $key
    };
}

/// The start of the keys of a list that comes from the core, one message per word (`key_prefix!("users-account-font-")` and the word
/// `atkinson` are the key `users-account-font-atkinson`): it tells the arch test that those messages are used.
macro_rules! key_prefix {
    ($key:literal) => {
        $key
    };
}

pub(crate) use key;
pub(crate) use key_prefix;
pub(crate) use t;
