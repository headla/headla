//! Items: the row type, query parameters, filter JSON and value validation.

mod batch;
mod bytes;
mod column_value;
pub mod counts;
pub mod csv;
mod cursor;
pub mod decimal;
pub mod events;
pub mod expr;
mod filter;
mod html;
mod html_nesting;
mod html_read;
mod html_writer;
mod json_once;
mod kept;
mod key;
mod key_ref;
mod max_limit;
mod query;
mod query_size;
mod refusal;
mod repeated;
pub mod revisions;
pub mod rules;
pub mod search;
mod shared;
mod sort;
pub mod text_key;
pub mod unknown;
pub mod value;

pub use batch::{Change, Failed, Recalc, Write};
pub use bytes::held as held_bytes;
pub use column_value::{ColumnValue, Row};
pub use cursor::{Cursor, MAX_CURSOR};
pub use filter::{filter_fields, operators, variables, OperatorMeta, OperatorSpec, ValueShape};
pub use html::{escape_html, sanitize_html};
pub use json_once::json_body;
pub(crate) use json_once::json_param;
pub use kept::{Keep, Kept, ShownSoFar};
#[cfg(feature = "server")]
pub use key::system_id;
pub use key::Key;
pub use key_ref::KeyRef;
pub use max_limit::{check_item_bytes, check_shown_bytes, MaxLimit};
pub(crate) use query::bracket_path;
#[cfg(test)]
pub(crate) use query::pairs;
pub use query::{rows_before_page, Query, DEFAULT_LIMIT, MAX_LIMIT};
pub use query_size::{check_policy_filter, check_words, MOST_CONDITIONS};
pub use refusal::{shape_refusal, told, told_each, told_names};
pub(crate) use refusal::{told_within, TOLD_CHARS};
pub use repeated::refuse_repeated;
pub use shared::{SharedValues, ValuePool};
pub use sort::{parse_sort, sort_by_keys, SortKey};
pub use value::{check_default, coerce};

use serde_json::{Map, Value};

/// One item as a JSON object.
pub type Item = Map<String, Value>;

/// Deepest relational nesting allowed in `fields` and filters.
pub const MAX_RELATION_DEPTH: usize = 5;

/// The item's `id` as a key (a number, a UUID or a text key).
pub fn pk(item: &Item) -> Option<Key> {
    item.get("id").and_then(Key::read_value)
}
