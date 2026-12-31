//! The SQL of the `string` field type: short text.

use crate::query::types::ilike;
use crate::query::type_support::TextColumn;
use headla_core::FieldType;

/// A short text (a title) weighs most in the rank of a searched list (issue #29).
pub static ENTRY: TextColumn = TextColumn::new(("string", 10, FieldType::String), ilike, 'A');
