//! The pages of the `items` feature.

mod collection_head;
pub mod content;
pub mod item;
pub mod reserved;

/// The key of an item as it came from the API: a number, a UUID (issue #286) or a text key (issue #509); None when it has none.
pub fn key_of(item: &headla_wire::items::Item) -> Option<headla_core::Key> {
    headla_core::Key::read_value(item.field("id"))
}
