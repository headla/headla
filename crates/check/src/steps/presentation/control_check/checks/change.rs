//! Change: with the first value in and the control left, the second value is put in over it (after select-all in a box that takes text;
//! with the acts of the script in a control whose value is picked, which changes the choice or adds to it); the control shows the second
//! value and the API holds exactly that.
//!
//! The closest check is `retype.rs`: it reads the box while the second value is typed and saves nothing, and the controls whose value is
//! picked leave it out, so their second value would never be tried.

use super::judge::stored_matches;
use super::{Check, Field, Outcome};
use headla::libs::core::registry::Entry;

pub struct Change;

pub static ENTRY: Change = Change;

impl Entry for Change {
    fn id(&self) -> &'static str {
        "change"
    }

    fn order(&self) -> u16 {
        25
    }
}

/// Go back to the box of the control, as a person does before the second value: everything in it selected, or only a click when the box
/// holds the word that is being typed and not the value (tags).
async fn back_to_box(f: &Field<'_>) -> Result<(), String> {
    let entry = f.sel(f.script.entry);
    if f.script.entry.is_empty() {
        Ok(())
    } else if f.script.skipped("retype").is_some() {
        f.a.click(&entry).await
    } else {
        f.a.select_all(&entry).await
    }
}

impl Check for Change {
    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            let (first, second) = (f.script.first, f.script.second);
            f.put_first().await?;
            f.shows(first.shown, "after the first value").await?;
            back_to_box(f).await?;
            f.acts(second.acts, false).await?;
            f.leave().await?;
            f.shows(second.shown, "after the second value was put in over the first").await?;
            let held = f.saved(&format!("change {}", f.control)).await?;
            if !stored_matches(second.stored, &held) {
                return Err(format!("changed from {:?} to {:?}, the API holds {held}, not {}", first.shown, second.shown, second.stored));
            }
            Ok(format!("{:?} changed to {:?}, saved as {held}", first.shown, second.shown))
        })
    }
}
