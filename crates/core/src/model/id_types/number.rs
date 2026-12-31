//! The `number` ID type: whole numbers from a `bigserial` column (the type every collection had before ID types).

use crate::model::id_types::{IdTypeSpec, KeyKind};
use crate::registry::Entry;

#[derive(Debug)]
pub struct Number;

pub static ENTRY: Number = Number;

impl Entry for Number {
    fn id(&self) -> &'static str {
        "number"
    }

    fn order(&self) -> u16 {
        0
    }
}

impl IdTypeSpec for Number {
    fn key_description(&self) -> &'static str {
        "`1, 2, 3` from a counter (`bigserial`)"
    }

    fn shows(&self) -> &'static str {
        "how many items there are"
    }

    fn key_kind(&self) -> KeyKind {
        crate::model::key_kinds::number::kind()
    }
}
