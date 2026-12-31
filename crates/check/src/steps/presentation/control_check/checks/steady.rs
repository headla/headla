//! A form that stays put while the choices of its relation fields load (issue #1394): on the page of a saved item the answers with the choices are
//! held back, the place of every field is noted, the answers go, and no field has moved by more than 1 px. The list of a picker never said
//! that there is nothing to pick from, and until its labels are there no saved tag can be taken out or picked (issue #1698). This is the check at 1440 px; `steady_phone.rs` runs the same at 390 px.
//!
//! The closest check is `early` (`early.rs`), which also holds the answers back on a saved item. It cannot be extended: it opens a list and
//! only runs for the controls that open one, and this one measures where the fields are, for every control with a relation.

use super::page::id_of;
use super::{Check, Field, Outcome};
use crate::target::Request;
use headla::libs::core::presentation::script::Setup;
use headla::libs::core::registry::Entry;
use serde_json::{json, Value};

pub struct Steady;

pub static ENTRY: Steady = Steady;

impl Entry for Steady {
    fn id(&self) -> &'static str {
        "steady"
    }

    fn order(&self) -> u16 {
        96
    }
}

/// From now on the page holds back every answer with the items of a related collection until `window.__steady.go()`, and notes if a list ever
/// said that there is nothing to pick (an element with a test id that ends in `-empty` inside a `.rel-list`).
const PLANT: &str = "(() => { const real = window.fetch.bind(window); let go; const gate = new Promise(r => { go = r; }); \
    window.__steady = { go, held: 0, empty: false }; \
    window.fetch = async (input, init) => { const url = typeof input === 'string' ? input : input.url; \
      if (url.includes('/items/cc_')) { window.__steady.held++; await gate; } return real(input, init); }; \
    new MutationObserver(() => { if (document.querySelector('.rel-list [data-testid$=-empty]')) window.__steady.empty = true; }) \
      .observe(document.body, { childList: true, subtree: true }); return true; })()";

/// The page is drawn, and an answer it waits for is held back.
const LOADING: &str = "window.__steady.held > 0 && !!document.querySelector('.item-card[data-loading=true]')";

/// The place of every field box of the form (its test id and its distance from the top of the page), as one text.
const PLACES: &str = "JSON.stringify([...document.querySelectorAll('[data-testid^=field-box-]')] \
    .map(e => [e.dataset.testid, Math.round((e.getBoundingClientRect().top + scrollY) * 10) / 10]))";

/// The fields of `before` that are somewhere else in `after`, with the two places, one line each. A field that was not there before is new,
/// not moved.
pub fn moved(before: &[(String, f64)], after: &[(String, f64)]) -> Vec<String> {
    before
        .iter()
        .filter_map(|(id, was)| {
            let now = after.iter().find(|(k, _)| k == id)?.1;
            ((now - was).abs() > 1.0).then(|| format!("{id} went from {was} px to {now} px"))
        })
        .collect()
}

fn places(text: &str) -> Vec<(String, f64)> {
    let all: Vec<(String, f64)> = serde_json::from_str(text).unwrap_or_default();
    all
}

/// What the tag picker lets a person do before its labels are there: the number of its chips, of the buttons in them that can be seen, and of the
/// options of its open list, and what the list says.
const TAGS: &str = "(() => { const chips = [...document.querySelectorAll('[data-testid=field-tag_picker] .chip')]; \
    const seen = chips.flatMap(c => [...c.querySelectorAll('button')]).filter(b => getComputedStyle(b).visibility !== 'hidden'); \
    return [chips.length, seen.length, document.querySelectorAll('.popover [role=option]').length, \
      (document.querySelector('.popover .listbox')?.innerText || '').trim()].join(' '); })()";

/// The ids of the rows of the collection that the field `key` picks from.
pub async fn rows_of(f: &Field<'_>, key: &str) -> Result<Vec<Value>, String> {
    let answer = f.t.call(Request::new("GET", &format!("/items/cc_{key}?fields=id")).token(Some(f.token))).await;
    let ids: Vec<Value> = answer.data().as_array().into_iter().flatten().filter_map(|r| r.get("id").cloned()).collect();
    if ids.is_empty() {
        return Err(format!("{key} has no rows to pick from: {}", answer.text));
    }
    Ok(ids)
}

/// The list of the tag picker, opened while its choices load, offers nothing, and no saved tag has a remove button.
async fn tags_wait(f: &Field<'_>, saved: usize) -> Result<(), String> {
    f.a.click("[data-testid=field-tag_picker-open]").await?;
    f.a.wait(".popover .listbox").await?;
    let got = f.a.eval::<String>(TAGS).await?;
    f.a.press("Escape").await?;
    f.a.wait_until("the list of the tags to close", "!document.querySelector('.popover')").await?;
    let want = format!("{saved} 0 0 Loading");
    if got == want {
        return Ok(());
    }
    Err(format!("while the tags load, their chips, remove buttons, options and words of the list are {got:?}, not {want:?}"))
}

/// Open the item `id` from its list, as a person does, with the script `plant` run on the page just before.
pub async fn open_with(f: &Field<'_>, id: &str, plant: &str) -> Result<(), String> {
    let row = format!("[data-testid=item-row][data-id={id:?}] [data-testid=row-link]");
    f.a.goto(&format!("/admin/content/{}", super::setup::COLLECTION)).await?;
    f.a.wait(&row).await?;
    f.a.settled().await?;
    f.a.eval::<bool>(plant).await?;
    f.a.eval::<bool>(&format!("(document.querySelector({row:?}).click(), true)")).await.map(|_| ())
}

/// The whole check on a saved item, in the browser of `f`.
pub async fn hold_and_compare(f: &Field<'_>) -> Result<String, String> {
    // The fields of the collection share one form: the list picker's turn measures it for all.
    if f.control != "list-picker" {
        return Ok("the form is measured once, on the list picker".into());
    }
    // The item holds saved tags, so the box of the tag picker has chips to draw before its choices come (a box that grows by a line when
    // they do moves every field under it).
    let saved = rows_of(f, "tag_picker").await?;
    let body = json!({"name": "steady", "tag_picker": &saved});
    let made = f.t.call(Request::new("POST", &format!("/items/{}", super::setup::COLLECTION)).token(Some(f.token)).body(body)).await;
    let id = id_of(&made.data()["id"]).ok_or_else(|| format!("could not make an item: {}", made.text))?;
    let done = steady_on(f, &id, saved.len()).await;
    f.remove(&id).await;
    done
}

async fn steady_on(f: &Field<'_>, id: &str, tags: usize) -> Result<String, String> {
    open_with(f, id, PLANT).await?;
    f.a.wait_until("the form with its choices held back", LOADING).await?;
    f.a.settled().await?;
    tags_wait(f, tags).await?;
    f.a.settled().await?;
    let before = places(&f.a.eval::<String>(PLACES).await?);
    if !before.iter().any(|(k, _)| *k == format!("field-box-{}", f.key)) {
        return Err("the field is not drawn while its choices load".into());
    }
    f.a.eval::<bool>("(window.__steady.go(), true)").await?;
    f.loaded().await?;
    let after = places(&f.a.eval::<String>(PLACES).await?);
    let gone = moved(&before, &after);
    if !gone.is_empty() {
        return Err(format!("the fields moved when the choices came: {}", gone.join("; ")));
    }
    if f.a.eval::<bool>("window.__steady.empty").await? {
        return Err("a list said that there is nothing to pick while its choices were on their way".into());
    }
    Ok(format!("{} fields stayed in place when the choices came", before.len()))
}

impl Check for Steady {
    fn not_for(&self, script: &headla::libs::core::presentation::script::Script) -> Option<&'static str> {
        (!matches!(script.setup, Setup::Related(_))).then_some("the control has no choices from a relation")
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(hold_and_compare(f))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `judge_tests` in the folder above; it cannot be extended because it judges what a control shows, not places.
    #[test]
    fn a_field_that_went_down_more_than_a_pixel_is_named_and_a_new_field_is_not() {
        let at = |v: &[(&str, f64)]| v.iter().map(|(k, n)| (k.to_string(), *n)).collect::<Vec<_>>();
        let before = at(&[("a", 100.0), ("b", 200.0)]);
        assert_eq!(moved(&before, &at(&[("a", 100.5), ("b", 233.0), ("c", 300.0)])), ["b went from 200 px to 233 px"]);
        assert!(moved(&before, &at(&[("a", 100.0), ("b", 201.0)])).is_empty());
    }
}
