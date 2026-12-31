//! Touch, in the phone browser (390 px): the first value put in with taps instead of clicks shows as it does with the mouse; a
//! range-like control is also dragged with a finger, which moves its value and does not scroll the page.

use super::drag::{declared, stroke};
use super::{Check, Field, Outcome};
use crate::driver::pointer::Pointer;
use headla::libs::core::registry::Entry;

pub struct Touch;

pub static ENTRY: Touch = Touch;

impl Entry for Touch {
    fn id(&self) -> &'static str {
        "touch"
    }

    fn order(&self) -> u16 {
        110
    }
}

impl Check for Touch {
    fn phone(&self) -> bool {
        true
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            if !f.script.entry.is_empty() {
                f.a.tap(&f.sel(f.script.entry)).await?;
            }
            f.acts(f.script.first.acts, true).await?;
            f.a.tap("[data-testid=field-name]").await?;
            f.shows(f.script.first.shown, "after taps").await?;
            let Some(r) = declared(f).await? else {
                return Ok(format!("taps put in {:?}", f.script.first.shown));
            };
            let before: f64 = f.a.eval("scrollY").await?;
            let got = stroke(f.a, &f.wrapper(), Pointer::Touch, (r.thumb, r.y), 0.25).await?;
            let after: f64 = f.a.eval("scrollY").await?;
            if (after - before).abs() > 0.5 {
                return Err(format!("a finger drag scrolled the page from {before} to {after}"));
            }
            Ok(format!("taps put in {:?}; a finger drag gave {got} without scrolling", f.script.first.shown))
        })
    }
}
