//! Issue #1015: a collection of a single item can't have an ID a person types, so the New collection form never lets the two be picked
//! together. With "Single item" on, the choice "Text you type" is off and its line says why, a click on it changes nothing and the arrow
//! keys go past it; with "Text you type" chosen, the switch is off and a line under its label says why. Each way back opens the other
//! again. The lines are one line high, start at the label they belong to and are in the form's small grey help style; the switch keeps
//! its 44 px on a phone. Pictures of both states at 1440 and 390 px go to `shots/review-1015/`. The closest step is `text-keys`
//! (`text_keys.rs`), which makes a collection with "Text you type" through the same form; that file is near its 300-line limit, so this
//! is a file of its own. The refusal of the server is checked by `a_single_item_has_a_generated_key` (API test).

use crate::driver::{plain, Admin};
use std::path::Path;

// The step this file defines: it runs in the browser after the text keys step, and makes nothing.
crate::steps::auto_step!("single-item-ids", 393, |c, r| {
    let Some(a) = c.admin else {
        return r.record("single-item-ids", false, "needs the browser");
    };
    let detail = checked(a).await;
    a.resize(1280, 800).await.ok();
    match detail {
        Ok(d) => r.record("single-item-ids", true, d),
        Err(e) => r.record("single-item-ids", false, format!("{e} (at {})", a.path().await)),
    }
});

/// Where the pictures go.
const SHOTS: &str = "shots/review-1015";

const TEXT: &str = "[data-testid=collection-id-type-choice-text]";
const RANDOM: &str = "[data-testid=collection-id-type-choice-uuid4]";
const SINGLE: &str = "[data-testid=collection-single]";

/// The two controls and the line under the label of each: its words, its height in lines, how far it starts from its label, its style
/// beside the style of the hint under ID type, and the height of the control and how far the track of the switch is off its label's line.
const STATE: &str = "(() => { const q = s => document.querySelector(s), r = e => e ? e.getBoundingClientRect() : {left: 0, top: 0, height: 0}; \
  const look = e => { const s = getComputedStyle(e); return [s.fontSize, s.color, s.fontWeight].join(' '); }, wanted = look(q('[data-testid=collection-id-type-hint]')); \
  const part = (b, label) => { const d = document.getElementById(b.getAttribute('aria-describedby') || ''), l = b.querySelector(label); \
    return {off: b.disabled, on: b.getAttribute('aria-checked') === 'true', note: d ? d.innerText.trim() : '', height: r(b).height, \
      lines: d ? Math.round(r(d).height / (parseFloat(getComputedStyle(d).lineHeight) || 18)) : 0, note_left: d ? r(d).left - r(l).left : 0, \
      styled: !d || look(d) === wanted, \
      room: d && b.matches('.switch') ? r(b.nextElementSibling.firstElementChild).top - r(d).bottom : 99, mark_off: Math.abs(r(b.firstElementChild).top + r(b.firstElementChild).height / 2 - r(l).top - r(l).height / 2)}; }; \
  return [part(q('[data-testid=collection-id-type-choice-text]'), '.rd-label'), part(q('[data-testid=collection-single]'), '.switch-label')]; })()";

#[derive(serde::Deserialize, Debug, PartialEq)]
struct Part {
    off: bool,
    on: bool,
    note: String,
    height: f64,
    lines: f64,
    note_left: f64,
    styled: bool,
    /// The room between the line under the switch and the track of the next switch.
    room: f64,
    mark_off: f64,
}

/// The state of "Text you type" and of "Single item", each line under a label checked for its look.
async fn state(a: &Admin, phone: bool) -> Result<(Part, Part), String> {
    a.settled().await?;
    let (mut text, mut single): (Part, Part) = a.eval(STATE).await?;
    for p in [&mut text, &mut single] {
        p.note = plain(&p.note);
        let placed = p.lines <= 1.0 && p.note_left.abs() <= 1.0 && p.styled && p.mark_off <= 3.0 && p.room >= 12.0;
        if !placed || (phone && p.height < 44.0) {
            return Err(format!("a choice or its line of help does not line up with the form: {p:?}"));
        }
    }
    Ok((text, single))
}

/// What the form says under "Text you type" while nothing is in its way, and while "Single item" is on.
const TEXT_HELP: &str = "You give each item its ID, like a slug.";
const TEXT_OFF: &str = "A single item can't have an ID you type.";
/// What it says under "Single item" while "Text you type" is chosen.
const SINGLE_OFF: &str = "Not for the ID type \"Text you type\".";

/// A picture of the two controls at both widths, named after the state, with the state checked again on the phone.
async fn pictures(a: &Admin, name: &str, want: &(Part, Part)) -> Result<(), String> {
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        let (text, single) = state(a, width == 390).await?;
        if (&text.note, text.off, &single.note, single.off) != (&want.0.note, want.0.off, &want.1.note, want.1.off) {
            return Err(format!("at {width} px the form says {text:?} and {single:?}"));
        }
        for (part, at) in [(TEXT, "ids"), (SINGLE, "switch")] {
            a.eval::<bool>(&format!("(document.querySelector('{part}').scrollIntoView({{block: 'center'}}), true)")).await?;
            a.settled().await?;
            a.screenshot(Path::new(&format!("{SHOTS}/{name}-{at}-{width}.png"))).await?;
        }
    }
    a.resize(1440, 900).await
}

/// "Single item" on: "Text you type" is off and says why, a click changes nothing, and the arrow keys go past it.
async fn single_first(a: &Admin) -> Result<(), String> {
    a.click(SINGLE).await?;
    let now = state(a, false).await?;
    if !now.0.off || now.0.note != TEXT_OFF || !now.1.on || now.1.off || !now.1.note.is_empty() {
        return Err(format!("with Single item on the form shows {now:?}"));
    }
    a.eval::<bool>(&format!("(document.querySelector('{TEXT}').click(), document.querySelector('{RANDOM}').focus(), true)")).await?;
    a.press("ArrowUp").await?;
    let (text, _) = state(a, false).await?;
    let chosen = a.text_attr("[data-testid=collection-id-type-choice] [aria-checked=true]", "data-value").await?;
    if text.on || chosen != "number" {
        return Err(format!("the arrow up from Random code went to {chosen:?}, not past Text you type to Generated number"));
    }
    pictures(a, "single", &now).await?;
    a.click(SINGLE).await
}

/// "Text you type" chosen: "Single item" is off and says why, until another ID type is chosen.
async fn text_first(a: &Admin) -> Result<(), String> {
    let (text, single) = state(a, false).await?;
    if text.off || text.note != TEXT_HELP || single.off || single.on {
        return Err(format!("with Single item off again the form shows {text:?} and {single:?}"));
    }
    a.click(TEXT).await?;
    let now = state(a, false).await?;
    if !now.0.on || now.0.off || now.0.note != TEXT_HELP || !now.1.off || now.1.on || now.1.note != SINGLE_OFF {
        return Err(format!("with Text you type chosen the form shows {now:?}"));
    }
    pictures(a, "text", &now).await?;
    a.click(RANDOM).await?;
    let (_, single) = state(a, false).await?;
    if single.off || !single.note.is_empty() {
        return Err(format!("with Random code chosen again Single item is {single:?}"));
    }
    Ok(())
}

async fn checked(a: &Admin) -> Result<String, String> {
    super::id_types::open_form(a, SHOTS).await?;
    single_first(a).await?;
    text_first(a).await?;
    a.press("Escape").await?;
    Ok(format!("Single item turns Text you type off ({TEXT_OFF:?}) and Text you type turns Single item off ({SINGLE_OFF:?}), each until the other is let go"))
}
