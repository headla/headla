//! The `uuid4` ID type: a random UUID (version 4) for each item. The default of a new collection in the admin: the key shows in
//! public API paths and website URLs, so it reveals nothing about when the item was made.

use crate::model::id_types::{IdTypeSpec, KeyKind};
use crate::registry::Entry;

#[derive(Debug)]
pub struct Uuid4;

pub static ENTRY: Uuid4 = Uuid4;

impl Entry for Uuid4 {
    fn id(&self) -> &'static str {
        "uuid4"
    }

    fn order(&self) -> u16 {
        10
    }
}

impl IdTypeSpec for Uuid4 {
    fn key_description(&self) -> &'static str {
        "a random UUID (version 4), the default"
    }

    fn shows(&self) -> &'static str {
        "nothing: the safe choice for public pages and addresses"
    }

    fn key_kind(&self) -> KeyKind {
        crate::model::key_kinds::uuid::kind()
    }

    #[cfg(feature = "server")]
    fn new_key(&self) -> Option<crate::items::Key> {
        Some(crate::items::Key::random())
    }
}
