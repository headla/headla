//! A picker opened early (issue #1329): on the page of a saved item, reached from the list, the picker is opened the moment it is drawn, while
//! the answers with the choices of the relation fields are held back. Its list stays open and the keyboard stays in the field when the page
//! takes the focus and when the answers come; then the first value is picked from it.
//!
//! The closest check is `unsaved` (`unsaved.rs`), which also uses a picker on a saved item. It cannot be extended: it runs on every control and
//! waits until the page has loaded, and this one is about the time before that.

use super::setup::COLLECTION;
use super::{Check, Field, Outcome};
use crate::target::Request;
use headla::libs::core::presentation::script::{Act, Script};
use headla::libs::core::registry::Entry;
use serde_json::json;

pub struct Early;

pub static ENTRY: Early = Early;

impl Entry for Early {
    fn id(&self) -> &'static str {
        "early"
    }

    fn order(&self) -> u16 {
        95
    }
}

/// From now on the page holds back every answer with the items of a related collection until `window.__early.go()`, and `OPENER` is focused
/// and clicked as soon as it is on the page, as a person does who knows where it is.
const PLANT: &str = "(() => { const real = window.fetch.bind(window); let go; const gate = new Promise(r => { go = r; }); \
    window.__early = { go, held: 0 }; \
    window.fetch = async (input, init) => { const url = typeof input === 'string' ? input : input.url; \
      if (url.includes('/items/cc_')) { window.__early.held++; await gate; } return real(input, init); }; \
    const look = new MutationObserver(() => { const el = document.querySelector(OPENER); if (el) { look.disconnect(); el.focus(); el.click(); } }); \
    look.observe(document.body, { childList: true, subtree: true }); return true; })()";

/// The form is still loading, and an answer it waits for is held back.
const LOADING: &str = "window.__early.held > 0 && !!document.querySelector('.item-card[data-loading=true]')";

/// What a click opens the list of the control with, when its first value is picked from a list.
fn opener(script: &Script) -> Option<&'static str> {
    match script.first.acts {
        [Act::Click(open), Act::Pick(from, _), ..] if from.starts_with(".popover") => Some(open),
        _ => None,
    }
}

/// The list is open and the keyboard is in the field (its list is drawn inside it).
async fn still_open(f: &Field<'_>, when: &str) -> Result<(), String> {
    let js = format!(
        "[!!document.querySelector('.popover'), !!document.activeElement?.closest({:?})].join(' ')",
        f.wrapper()
    );
    match f.a.eval::<String>(&js).await?.as_str() {
        "true true" => Ok(()),
        "false true" | "false false" => Err(format!("{when}, the list is closed; the focus is on {}", f.focus().await)),
        _ => Err(format!("{when}, the list is open but the focus is on {}", f.focus().await)),
    }
}

async fn opened_early(f: &Field<'_>, id: &str, open: &str) -> Result<(), String> {
    let row = format!("[data-testid=item-row][data-id={id:?}] [data-testid=row-link]");
    f.a.goto(&format!("/admin/content/{COLLECTION}")).await?;
    f.a.wait(&row).await?;
    f.a.settled().await?;
    f.a.eval::<bool>(&PLANT.replace("OPENER", &format!("{:?}", f.sel(open)))).await?;
    f.a.eval::<bool>(&format!("(document.querySelector({row:?}).click(), true)")).await?;
    f.a.wait_until("the list of the picker", "!!document.querySelector('.popover')").await?;
    // The page takes the focus a moment after it is drawn: it has had its turn once the page is still.
    f.a.settled().await?;
    if !f.a.eval::<bool>(LOADING).await? {
        return Err("the page had loaded before its answers were let go".into());
    }
    still_open(f, "while the page loads").await?;
    f.a.eval::<bool>("(window.__early.go(), true)").await?;
    f.loaded().await?;
    still_open(f, "once the page has loaded").await?;
    f.acts(&f.script.first.acts[1..], false).await?;
    f.leave().await?;
    f.shows(f.script.first.shown, "after a pick from the list opened early").await
}

impl Check for Early {
    fn not_for(&self, script: &Script) -> Option<&'static str> {
        opener(script).is_none().then_some("no click opens a list its value is picked from")
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            let open = opener(&f.script).ok_or("no click opens its list")?;
            let made = f
                .t
                .call(Request::new("POST", &format!("/items/{COLLECTION}")).token(Some(f.token)).body(json!({"name": "early"})))
                .await;
            let id = super::page::id_of(&made.data()["id"]).ok_or_else(|| format!("could not make an item: {}", made.text))?;
            let done = opened_early(f, &id, open).await;
            f.remove(&id).await;
            done?;
            Ok("a list opened while the page loads stays open and keeps the focus".into())
        })
    }
}
