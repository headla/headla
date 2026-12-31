//! The `text` ID type in the admin (issue #509): the person types each item's key, such as a slug or a code. Its name and its line of help.

use super::IdTypeView;
use crate::i18n::t;
use headla_core::Entry;

pub struct Text;

pub static ENTRY: Text = Text;

impl Entry for Text {
    fn id(&self) -> &'static str {
        "text"
    }

    fn order(&self) -> u16 {
        40
    }
}

impl IdTypeView for Text {
    fn name(&self) -> String {
        t!("model-model-id-type-text")
    }

    fn help(&self) -> String {
        t!("model-model-id-type-text-help")
    }
}
