//! The SQL of the `text` field type: long text.

use crate::query::type_support::TextColumn;
use crate::query::types::ilike;
use headla_core::FieldType;

/// A long text is found by its letters and, in the search language of its collection, by its words (`full_text`, issue #293: the search adds
/// the words, `query::full_text::letters_or_words`), and weighs least in the rank of a searched list (issue #29).
pub static ENTRY: TextColumn =
    TextColumn::new(("text", 20, FieldType::Text), ilike, 'D').full_text();
