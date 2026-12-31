//! The `number` ID type in the admin: a whole number from a counter. Its name and the line that says what the key shows of an item.

use super::IdTypeView;
use crate::i18n::t;
use headla_core::Entry;

pub struct Number;

pub static ENTRY: Number = Number;

impl Entry for Number {
    fn id(&self) -> &'static str {
        "number"
    }

    fn order(&self) -> u16 {
        30
    }
}

impl IdTypeView for Number {
    fn name(&self) -> String {
        t!("model-model-id-type-number")
    }

    fn help(&self) -> String {
        t!("model-model-id-type-number-help")
    }
}
