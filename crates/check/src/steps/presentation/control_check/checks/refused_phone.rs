//! The same as `refused` (issue #1698), in the phone browser (390 px). The closest check is `refused.rs`, which this one calls; it exists only
//! because a check runs in one browser.

use super::{Check, Field, Outcome};
use headla::libs::core::presentation::script::Script;
use headla::libs::core::registry::Entry;

pub struct RefusedPhone;

pub static ENTRY: RefusedPhone = RefusedPhone;

impl Entry for RefusedPhone {
    fn id(&self) -> &'static str {
        "refused-phone"
    }

    fn order(&self) -> u16 {
        99
    }
}

impl Check for RefusedPhone {
    fn phone(&self) -> bool {
        true
    }

    fn not_for(&self, script: &Script) -> Option<&'static str> {
        super::refused::ENTRY.not_for(script)
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        super::refused::ENTRY.run(f)
    }
}
