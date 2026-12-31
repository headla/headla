//! The `text` ID type (issue #509): the person gives each item its key when they make it, for example a slug (`about-us`) or a code
//! (`SKU-001`). The key is of the `text` kind (`model/key_kinds/text.rs`, the rule of `items/text_key.rs`), is unique in its
//! collection (it is the primary key) and never changes after: an update ignores `id`, as it does for every ID type.

use crate::model::id_types::{IdTypeSpec, KeyKind};
use crate::registry::Entry;

#[derive(Debug)]
pub struct Text;

pub static ENTRY: Text = Text;

impl Entry for Text {
    fn id(&self) -> &'static str {
        "text"
    }

    fn order(&self) -> u16 {
        30
    }
}

impl IdTypeSpec for Text {
    fn key_description(&self) -> &'static str {
        "a key the person types (1 to 64 letters, digits, `-` or `_`, starting with a letter; unique; never changes)"
    }

    fn shows(&self) -> &'static str {
        "what the person writes in it"
    }

    fn key_kind(&self) -> KeyKind {
        crate::model::key_kinds::text::kind()
    }

    fn key_help(&self) -> &'static str {
        "primary-key-given"
    }

    fn given_by_person(&self) -> bool {
        true
    }
}
