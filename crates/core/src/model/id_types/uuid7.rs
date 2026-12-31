//! The `uuid7` ID type: a time-ordered UUID (version 7) for each item. Its first 48 bits are the creation time in milliseconds, so
//! the keys of a collection grow over time: indexes stay compact and new rows go at the end. Made by Headla (PostgreSQL 16 and 17
//! have no `uuidv7()`).

use crate::model::id_types::{IdTypeSpec, KeyKind};
use crate::registry::Entry;

#[derive(Debug)]
pub struct Uuid7;

pub static ENTRY: Uuid7 = Uuid7;

impl Entry for Uuid7 {
    fn id(&self) -> &'static str {
        "uuid7"
    }

    fn order(&self) -> u16 {
        20
    }
}

impl IdTypeSpec for Uuid7 {
    fn key_description(&self) -> &'static str {
        "a UUID (version 7) whose first 48 bits are the time in milliseconds"
    }

    fn shows(&self) -> &'static str {
        "when the item was made; new rows go at the end of the primary key index, which stays compact"
    }

    fn key_kind(&self) -> KeyKind {
        crate::model::key_kinds::uuid::kind()
    }

    fn time_ordered(&self) -> bool {
        true
    }

    #[cfg(feature = "server")]
    fn new_key(&self) -> Option<crate::items::Key> {
        Some(crate::items::Key::time_ordered())
    }
}
