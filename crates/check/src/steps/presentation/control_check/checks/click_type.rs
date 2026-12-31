//! Click and type: on a blank form, a click on the control and the first value of its script put in; once the control is left it
//! shows that value.

use super::{Check, Field, Outcome};
use headla::libs::core::registry::Entry;

pub struct ClickType;

pub static ENTRY: ClickType = ClickType;

impl Entry for ClickType {
    fn id(&self) -> &'static str {
        "click-type"
    }

    fn order(&self) -> u16 {
        10
    }
}

impl Check for ClickType {
    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            f.put_first().await?;
            f.shows(f.script.first.shown, "after a click and the first value").await?;
            Ok(format!("shows {:?}", f.script.first.shown))
        })
    }
}
