//! Clear: with the first value in, the control is emptied (its own clear acts, or select-all and Backspace in its box); it shows nothing
//! once left, and a saved item holds null.

use super::{need, Check, Field, Outcome};
use headla::libs::core::presentation::script::Script;
use headla::libs::core::registry::Entry;
use serde_json::Value;

pub struct Clear;

pub static ENTRY: Clear = Clear;

impl Entry for Clear {
    fn id(&self) -> &'static str {
        "clear"
    }

    fn order(&self) -> u16 {
        30
    }
}

impl Check for Clear {
    fn needs(&self, s: &Script) -> Result<(), &'static str> {
        need(!s.entry.is_empty() || !s.clear.is_empty(), "a box, or the acts that empty the control")
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            f.put_first().await?;
            if f.script.clear.is_empty() {
                f.a.select_all(&f.sel(f.script.entry)).await?;
                f.a.erase().await?;
            } else {
                f.acts(f.script.clear, false).await?;
            }
            f.leave().await?;
            f.shows("", "after it was cleared").await?;
            match f.saved(&format!("clear {}", f.control)).await? {
                Value::Null => Ok("emptied: shows nothing and is saved as null".into()),
                Value::Array(a) if a.is_empty() => Ok("emptied: shows nothing and is saved as an empty list".into()),
                other => Err(format!("emptied, the saved item holds {other}")),
            }
        })
    }
}
