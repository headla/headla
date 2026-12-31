//! The same as `steady` (issue #1394), in the phone browser (390 px): the fields of the form stay where they are when the choices of the
//! relation fields come. The closest check is `steady.rs`, which this one calls; it exists only because a check runs in one browser.

use super::{Check, Field, Outcome};
use headla::libs::core::presentation::script::Script;
use headla::libs::core::registry::Entry;

pub struct SteadyPhone;

pub static ENTRY: SteadyPhone = SteadyPhone;

impl Entry for SteadyPhone {
    fn id(&self) -> &'static str {
        "steady-phone"
    }

    fn order(&self) -> u16 {
        97
    }
}

impl Check for SteadyPhone {
    fn phone(&self) -> bool {
        true
    }

    fn not_for(&self, script: &Script) -> Option<&'static str> {
        super::steady::ENTRY.not_for(script)
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        super::steady::ENTRY.run(f)
    }
}
