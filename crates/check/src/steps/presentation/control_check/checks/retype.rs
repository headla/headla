//! Select-all and retype: with the first value in the box, everything in it is selected and the second value typed; the box holds
//! exactly the second value while it is typed and after it is left, never the old text with the new after it.

use super::{need, Check, Field, Outcome};
use headla::libs::core::presentation::script::{Act, Script};
use headla::libs::core::registry::Entry;

pub struct Retype;

pub static ENTRY: Retype = Retype;

impl Entry for Retype {
    fn id(&self) -> &'static str {
        "retype"
    }

    fn order(&self) -> u16 {
        20
    }
}

impl Check for Retype {
    fn needs(&self, s: &Script) -> Result<(), &'static str> {
        need(!s.entry.is_empty(), "a box to type in")
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            f.put_first().await?;
            f.a.select_all(&f.sel(f.script.entry)).await?;
            f.acts(f.script.second.acts, false).await?;
            let typed: String = f.script.second.acts.iter().filter_map(|a| if let Act::Type(t) = a { Some(*t) } else { None }).collect();
            // While it is typed the box holds the text typed, or the value it makes (a slug, a colour written out).
            f.shows(&format!("{typed}|{}", f.script.second.shown), "while the second value is typed over the first").await?;
            f.leave().await?;
            f.shows(f.script.second.shown, "after the second value was typed over the first").await?;
            Ok(format!("{:?} typed over {:?} shows {:?}", f.script.second.shown, f.script.first.shown, f.script.second.shown))
        })
    }
}
