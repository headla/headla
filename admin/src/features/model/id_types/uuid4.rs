//! The `uuid4` ID type in the admin: a random UUID (version 4), the default of a new collection. Its name and the line that says what the key shows of an item.

use super::IdTypeView;
use crate::i18n::t;
use headla_core::Entry;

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

impl IdTypeView for Uuid4 {
    fn name(&self) -> String {
        t!("model-model-id-type-uuid4")
    }

    fn help(&self) -> String {
        t!("model-model-id-type-uuid4-help")
    }
}
