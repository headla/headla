//! Invalid input: each text of the script that is not a value of the control, typed key by key into its box and left, stays in the box
//! as typed, marked invalid, with a message; never silently changed or dropped (and a slider does not draw a number off its scale as the end
//! of the scale). Save keeps the form open and the API gets nothing. Each is typed
//! into a blank form and over the first value: a control that falls back to the good value it held would save that without a word.

use super::drag::declared;
use super::judge::{kept_invalid, Seen};
use super::setup::COLLECTION;
use super::{need, Check, Field, Outcome};
use crate::target::Request;
use headla::libs::core::presentation::script::Script;
use headla::libs::core::registry::Entry;

pub struct Invalid;

pub static ENTRY: Invalid = Invalid;

impl Entry for Invalid {
    fn id(&self) -> &'static str {
        "invalid"
    }

    fn order(&self) -> u16 {
        50
    }
}

/// Type text that is not a value into the box `entry` (`over`: over the first value, put in before) and leave it: what the field then shows.
pub async fn typed_and_left(f: &Field<'_>, (entry, typed): (&str, &str), over: bool) -> Result<Seen, String> {
    let at = f.sel(entry);
    if over {
        f.put_first().await?;
        f.a.select_all(&at).await?;
    } else {
        f.a.click(&at).await?;
    }
    f.a.type_keys(typed).await?;
    f.leave().await?;
    f.seen(entry).await
}

/// On a scale, a text that is no number on it leaves the thumb hollow: a thumb at the end would read as the highest value.
async fn thumb_is_hollow(f: &Field<'_>, typed: &str) -> Result<(), String> {
    let Some(r) = declared(f).await? else {
        return Ok(());
    };
    if typed.parse::<f64>().is_ok_and(|v| v >= r.min && v <= r.max) {
        return Ok(());
    }
    let hollow = format!("!!document.querySelector({:?} + ' .slider.unset')", f.wrapper());
    if f.a.eval::<bool>(&hollow).await? {
        Ok(())
    } else {
        Err(format!("{typed:?} is not on the scale, but the thumb stands as if it had a value"))
    }
}

/// What a part of the field says as its value to a screen reader (`aria-valuenow`) is a number, or nothing is said: text is no value.
async fn says_a_number(f: &Field<'_>) -> Result<(), String> {
    let js = format!(
        "[...document.querySelectorAll({:?} + ' [aria-valuenow]')].map(e => e.getAttribute('aria-valuenow')).filter(v => !/^-?[0-9.]+$/.test(v)).join(', ')",
        f.wrapper()
    );
    let said: String = f.a.eval(&js).await?;
    if said.is_empty() {
        Ok(())
    } else {
        Err(format!("a screen reader is told that {said:?} is the number"))
    }
}

/// Save with the wrong text in: the form stays and the API gets nothing (an item it did get goes again).
async fn refused(f: &Field<'_>) -> Result<(), String> {
    let name = format!("invalid {}", f.control);
    f.a.type_into("[data-testid=field-name]", &name).await?;
    f.a.click("[data-testid=save]").await?;
    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
    let path = f.a.path().await;
    let r = f.t.call(Request::new("GET", &format!("/items/{COLLECTION}?filter[name][_eq]={name}")).token(Some(f.token))).await;
    if r.status != 200 {
        return Err(format!("whether the API got it is not known: the list answered {}: {}", r.status, r.text));
    }
    let saved = r.data().as_array().map_or(0, Vec::len);
    for item in r.data().as_array().into_iter().flatten() {
        if let Some(id) = super::page::id_of(&item["id"]) {
            f.remove(&id).await;
        }
    }
    if !path.ends_with("/new") || saved != 0 {
        return Err(format!("Save left the form (at {path}) and the API has {saved} item(s): {}", r.text));
    }
    Ok(())
}

impl Check for Invalid {
    fn needs(&self, s: &Script) -> Result<(), &'static str> {
        need(!s.entry.is_empty() && !s.invalid.is_empty(), "a box and text that is not a value")
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            for (entry, typed) in f.script.wrong_texts() {
                for over in [false, true] {
                    let place = if over { "over the first value" } else { "into a blank form" };
                    let wrong = |e: String| format!("{typed:?} typed {place}: {e}");
                    f.open_new().await?;
                    let seen = typed_and_left(f, (entry, typed), over).await.map_err(wrong)?;
                    kept_invalid(typed, &seen).map_err(|e| wrong(e.to_string()))?;
                    says_a_number(f).await.map_err(wrong)?;
                    thumb_is_hollow(f, typed).await.map_err(wrong)?;
                    refused(f).await.map_err(|e| wrong(format!("{typed:?} stays, but {e}")))?;
                }
            }
            Ok(format!("{:?} stay, marked, with a message, in a blank form and over a value; Save keeps the form", f.script.wrong_texts()))
        })
    }
}
