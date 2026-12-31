//! Paste: the text of the first value pasted into the box (a `paste` event that carries it) instead of typed; the control shows the same
//! as when it was typed.

use super::{need, Check, Field, Outcome};
use headla::libs::core::presentation::script::{Act, Script};
use headla::libs::core::registry::Entry;

pub struct Paste;

pub static ENTRY: Paste = Paste;

impl Entry for Paste {
    fn id(&self) -> &'static str {
        "paste"
    }

    fn order(&self) -> u16 {
        40
    }
}

impl Check for Paste {
    fn needs(&self, s: &Script) -> Result<(), &'static str> {
        need(!s.entry.is_empty() && !s.typed_text().is_empty(), "a box and text to put in it")
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            f.a.click(&f.sel(f.script.entry)).await?;
            for act in f.script.first.acts {
                match act {
                    Act::Type(text) => f.a.paste(text).await?,
                    other => f.act(other, false).await?,
                }
            }
            f.leave().await?;
            f.shows(f.script.first.shown, "after the first value was pasted").await?;
            Ok(format!("pasted {:?}, shows {:?}", f.script.typed_text(), f.script.first.shown))
        })
    }
}
