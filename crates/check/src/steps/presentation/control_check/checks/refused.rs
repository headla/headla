//! A form whose choices do not come (issue #1698): on the page of a saved item the answers with the choices of the relation fields are failures.
//! Every field with a relation is a locked box that says what it holds, with why its choices could not be loaded directly under it, and a save of
//! the form keeps every link. This is the check at 1440 px; `refused_phone.rs` runs the
//! same at 390 px.
//!
//! The closest check is `steady` (`steady.rs`), which holds the same answers back. It cannot be extended: there the answers come in the end, and
//! here they never do.

use super::page::id_of;
use super::setup::COLLECTION;
use super::steady::{open_with, rows_of};
use super::{Check, Field, Outcome};
use crate::target::Request;
use headla::libs::core::presentation::script::Script;
use headla::libs::core::registry::Entry;
use serde_json::{json, Value};

pub struct Refused;

pub static ENTRY: Refused = Refused;

impl Entry for Refused {
    fn id(&self) -> &'static str {
        "refused"
    }

    fn order(&self) -> u16 {
        98
    }
}

/// The fields with a relation, each on a collection of its own.
const RELATED: [&str; 4] = ["relation", "linked_item", "list_picker", "tag_picker"];

/// From now on every request for the items of a related collection fails.
const PLANT: &str = "(() => { const real = window.fetch.bind(window); \
    window.fetch = async (input, init) => { const url = typeof input === 'string' ? input : input.url; \
      return url.includes('/items/cc_') ? new Response(JSON.stringify({ title: 'Down', status: 500, detail: 'The server did not answer in time.', code: 'INTERNAL' }), \
        { status: 500, headers: { 'content-type': 'application/problem+json' } }) : real(input, init); }; return true; })()";

/// What is wrong with the related fields of the form (their keys, each with the words its box has to say), one line each; empty when nothing is.
/// Each is one locked box with nothing to press, all are equally high, and the message stands directly under the box.
const WRONG: &str = "(want => { const wrong = [], heights = new Set(); for (const [k, words] of want) { const field = document.querySelector(`[data-testid=field-box-${k}]`); \
      const box = field?.querySelector('.read-value-text'), alert = field?.querySelector('[role=alert]'); \
      if (!box || !alert) { wrong.push(`${k} has no locked box or no message`); continue; } \
      const said = alert.innerText.trim(), held = box.innerText.trim(), b = box.getBoundingClientRect(), a = alert.getBoundingClientRect(); heights.add(Math.round(b.height)); \
      if (said !== 'The choices could not be loaded. The server did not answer in time. Reload the page to try again.') wrong.push(`${k} says ${JSON.stringify(said)}`); \
      if (held !== words) wrong.push(`${k} holds ${JSON.stringify(held)}, not ${JSON.stringify(words)}`); \
      if (!box.querySelector('.read-lock[aria-label]')) wrong.push(`${k} has no lock mark`); \
      if (field.querySelector('button, input')) wrong.push(`${k} can be pressed`); \
      if (a.top < b.bottom || a.top - b.bottom > 8 || Math.abs(a.left - b.left) > 1) wrong.push(`the message of ${k} is not directly under its box`); \
      if (alert.scrollWidth > alert.clientWidth + 1) wrong.push(`the message of ${k} is cut off`); } \
    if (heights.size !== 1) wrong.push(`the boxes are ${[...heights].join(', ')} px high`); \
    return wrong.join('; '); })";

/// The links of the item, as the API holds them.
async fn links(f: &Field<'_>, id: &str) -> Result<Value, String> {
    let path = format!("/items/{COLLECTION}/{id}?fields={}", RELATED.join(","));
    let r = f.t.call(Request::new("GET", &path).token(Some(f.token))).await;
    match r.status {
        200 => Ok(r.data().clone()),
        status => Err(format!("reading item {id} answered {status}: {}", r.text)),
    }
}

/// The review pictures of the related fields, when the run asks for them.
async fn pictures(f: &Field<'_>) -> Result<(), String> {
    let width = f.a.eval::<u64>("innerWidth").await?;
    for key in RELATED {
        if let Some(path) = crate::env::review_shot(&format!("choices-refused-{key}-{width}")) {
            f.a.screenshot_of(&format!("document.querySelector('[data-testid=field-box-{key}]')"), &path).await?;
        }
    }
    Ok(())
}

async fn refused_on(f: &Field<'_>, id: &str, tags: usize) -> Result<String, String> {
    let before = links(f, id).await?;
    open_with(f, id, PLANT).await?;
    f.a.wait(&f.wrapper()).await?;
    f.loaded().await?;
    let want = json!([["relation", "Linked item"], ["linked_item", "None"], ["list_picker", "None"], ["tag_picker", format!("{tags} items")]]);
    let wrong = f.a.eval::<String>(&format!("({WRONG})({want})")).await?;
    if !wrong.is_empty() {
        return Err(wrong);
    }
    pictures(f).await?;
    f.a.type_into("[data-testid=field-name]", "refused again").await?;
    f.a.click("[data-testid=save]").await?;
    f.a.wait_until("the list after saving", &format!("location.pathname === '/admin/content/{COLLECTION}'")).await?;
    let after = links(f, id).await?;
    if after != before {
        return Err(format!("the save changed the links from {before} to {after}"));
    }
    Ok("every related field says that its choices could not be loaded, and a save keeps the links".into())
}

impl Check for Refused {
    fn not_for(&self, script: &Script) -> Option<&'static str> {
        super::steady::ENTRY.not_for(script)
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            // The fields of the collection share one form: the list picker's turn reads it for all.
            if f.control != "list-picker" {
                return Ok("the form is read once, on the list picker".into());
            }
            // The other two fields stay empty: a row belongs to one item only there, and the checks in the other browsers use the same rows.
            let (tags, one) = (rows_of(f, "tag_picker").await?, rows_of(f, "relation").await?);
            let body = json!({"name": "refused", "tag_picker": &tags, "relation": one[0]});
            let made = f.t.call(Request::new("POST", &format!("/items/{COLLECTION}")).token(Some(f.token)).body(body)).await;
            let id = id_of(&made.data()["id"]).ok_or_else(|| format!("could not make an item: {}", made.text))?;
            let done = refused_on(f, &id, tags.len()).await;
            f.remove(&id).await;
            done
        })
    }
}
