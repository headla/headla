//! The `uuid7` ID type in the admin: a time-ordered UUID (version 7). Its name and the line that says what the key shows of an item.

use super::IdTypeView;
use crate::i18n::t;
use headla_core::Entry;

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

impl IdTypeView for Uuid7 {
    fn name(&self) -> String {
        t!("model-model-id-type-uuid7")
    }

    fn help(&self) -> String {
        t!("model-model-id-type-uuid7-help")
    }
}
