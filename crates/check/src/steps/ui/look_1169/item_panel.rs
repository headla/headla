//! The item page with the right panel open, at 901, 1024 and 1440 px (issue #1169): the tile of the collection stands level with the title, the
//! state chip is beside the title and not alone on a line, the buttons share the row of the title, the breadcrumb and the first box say all
//! their words, the rows of the form are the same distance apart, and a version of the history names its fields by their labels.
//! The rules are plain functions of the numbers one page gives (`faults`), so a unit test shows each one failing on bad numbers.

use super::{open, read};
use crate::driver::Admin;

/// What the page gives, in px.
#[derive(serde::Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Numbers {
    /// The middle of the tile minus the middle of the row of the title.
    tile_off: f64,
    /// The middle of the state chip is inside the title's own height.
    chip_beside: bool,
    /// The buttons start above the bottom of the title's row, and their tops differ by `actions_spread`.
    actions_beside: bool,
    actions_spread: f64,
    /// The width of the head, for the sentence about the buttons, and of the window, which decides whether a second row is allowed.
    head_width: f64,
    window_width: f64,
    /// The parts of the breadcrumb that are cut or ended with an ellipsis.
    cut_crumbs: Vec<String>,
    /// The Title box holds more text than it shows.
    input_cut: bool,
    /// From the bottom of a row of fields to the top of the next, over every card of the form.
    gaps: Vec<f64>,
    /// What the first version of the history says changed.
    versions: String,
}

/// The width of the head from which the buttons stand beside the title in a window under 1024 px: the `item-head` container query of
/// `action-bar.css`, 36 rem.
const HEAD_LIMIT: f64 = 576.0;
/// From this window width on, with the panel open, the buttons stand beside the title whatever the head is (issue #1324); from 901 to
/// 1023 px a second row is right, because the head has no room.
const BESIDE_FROM: f64 = 1024.0;

/// The faults of the numbers `n`, each a sentence.
pub fn faults(n: &Numbers) -> Vec<String> {
    let mut out = vec![];
    if n.tile_off.abs() > 3.0 {
        out.push(format!("the tile of the collection is {:.0} px off the middle of the title", n.tile_off));
    }
    if !n.chip_beside {
        out.push("the state chip does not stand beside the title".into());
    }
    // From 1024 px on the buttons stand beside the title (less important ones go into the "More" menu before the row breaks). Below it a head
    // under the CSS limit (`action-bar.css`) has no room for the title beside four buttons: they take one row of their own.
    if !n.actions_beside && (n.window_width >= BESIDE_FROM || n.head_width >= HEAD_LIMIT) {
        out.push(format!("the buttons drop to a row under the title (the head is {:.0} px wide)", n.head_width));
    }
    if n.actions_spread > 2.0 {
        out.push(format!("the buttons stand on two rows ({:.0} px apart)", n.actions_spread));
    }
    if !n.cut_crumbs.is_empty() {
        out.push(format!("the breadcrumb is cut: {:?}", n.cut_crumbs));
    }
    if n.input_cut {
        out.push("the text of the Title box is cut".into());
    }
    let (low, high) = n.gaps.iter().fold((f64::MAX, f64::MIN), |(l, h), g| (l.min(*g), h.max(*g)));
    if !n.gaps.is_empty() && high - low > 4.0 {
        out.push(format!("the rows of the form are {low:.0} to {high:.0} px apart: {:?}", n.gaps));
    }
    // The tail of a long list ("… (12)") is a count, not a name.
    let tokens: Vec<&str> = n.versions.split(", ").filter(|t| !t.starts_with('\u{2026}')).collect();
    if n.versions.is_empty() {
        out.push("the history has no version to read".into());
    } else if tokens.iter().any(|t| t.contains('_') || !t.starts_with(|c: char| c.is_uppercase())) {
        out.push(format!("a version names its fields by their keys: {:?}", n.versions));
    }
    out
}

const ITEM: &str = "(() => { const q = s => document.querySelector(s), R = e => e.getBoundingClientRect(), cy = r => (r.top + r.bottom) / 2;
  const tile = q('.page-head .coll-tile'), row = q('.page-head .title-row'), chip = q('.page-head .save-chip'), title = q('.page-head .title');
  const acts = [...document.querySelectorAll('.page-head .page-actions > *')].map(R);
  const crumbs = [...document.querySelectorAll('[data-testid=breadcrumbs] > a, [data-testid=breadcrumbs] > .current')];
  const input = q('[data-testid=field-title]'), by = new Map(), gaps = [];
  for (const b of document.querySelectorAll('.item-fields [data-testid^=field-box-]')) { if (!b.offsetParent) continue; if (!by.has(b.parentElement)) by.set(b.parentElement, []); // A long text starts at its tabs: its label stands in the middle of their 44 px (`item-header` and `control-markdown` hold that), so the tabs are measured.
    const l = b.querySelector('.md-bar') || b.querySelector('label, .label'), r = R(b); by.get(b.parentElement).push({ top: r.top, bottom: r.bottom, first: l ? R(l).top : r.top }); }
  for (const list of by.values()) { list.sort((x, y) => x.top - y.top); let top = null, bottom = null;
    for (const r of list) { if (top !== null && Math.abs(r.top - top) < 2) { bottom = Math.max(bottom, r.bottom); continue; } if (bottom !== null) gaps.push(r.first - bottom); top = r.top; bottom = r.bottom; } }
    const version = q('[data-testid=aside-versions] .version-btn > span:last-child');
  return JSON.stringify({ headWidth: R(q('.page-head.sticky')).width, windowWidth: innerWidth, tileOff: cy(R(tile)) - cy(R(row)), chipBeside: !chip || (cy(R(chip)) >= R(title).top && cy(R(chip)) <= R(title).bottom),
    actionsBeside: acts.length === 0 || acts[0].top < R(row).bottom - 4, actionsSpread: acts.length ? Math.max(...acts.map(r => r.top)) - Math.min(...acts.map(r => r.top)) : 0,
    cutCrumbs: crumbs.filter(c => c.scrollWidth > c.clientWidth + 1 || c.textContent.includes('\u{2026}')).map(c => c.textContent.trim()),
    inputCut: !!input && input.scrollWidth > input.clientWidth + 1, gaps, versions: version ? version.innerText.trim() : '' }); })()";

/// Open the first article at `w` px with the right panel open, take its picture, and give the faults found.
pub async fn check(a: &Admin, w: u32) -> Result<Vec<String>, String> {
    open(a, ("/admin/content/articles/1", "item-panel"), (w, 900), true).await?;
    a.wait("[data-testid=aside-versions] .version-btn").await?;
    let n: Numbers = read(a, ITEM).await?;
    Ok(faults(&n).into_iter().map(|f| format!("item page with the panel open at {w} px: {f}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Numbers {
        Numbers {
            chip_beside: true,
            actions_beside: true,
            gaps: vec![20.0, 22.0],
            versions: "ID, Title, Date updated".into(),
            ..Numbers::default()
        }
    }

    // The closest test is `each_rule_fails_on_its_own_bad_number` of `look_1169` (the rules of the library, form and tokens title); the
    // rules of the item page are a module of their own, so they have their own numbers.
    #[test]
    fn each_rule_of_the_item_page_fails_on_its_own_bad_number() {
        assert!(faults(&good()).is_empty());
        let bad = [
            Numbers { tile_off: 12.0, ..good() },
            Numbers { chip_beside: false, ..good() },
            Numbers { actions_beside: false, head_width: 600.0, ..good() },
            // From 1024 px on a narrow head is no excuse (issue #1324: 1200 px with the panel open has a head of about 536 px).
            Numbers { actions_beside: false, head_width: 530.0, window_width: 1200.0, ..good() },
            Numbers { actions_spread: 40.0, ..good() },
            Numbers { cut_crumbs: vec!["Cont\u{2026}".into()], ..good() },
            Numbers { input_cut: true, ..good() },
            Numbers { gaps: vec![20.0, 44.0], ..good() },
            Numbers { versions: "title, date_updated".into(), ..good() },
            Numbers { versions: String::new(), ..good() },
        ];
        for n in &bad {
            assert_eq!(faults(n).len(), 1, "{n:?}");
        }
    }
}
