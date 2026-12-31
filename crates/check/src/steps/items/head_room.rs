//! The head of the item page where room is short (issue #1023), measured for the step `item-header`: at the tablet widths, with the sidebar
//! and with the details panel open too, no button leaves the head, is stretched or stands alone, the page never scrolls sideways, the title
//! is whole with its state chip beside it where a line holds both, and a field the keyboard reaches stops below the head.

use super::form_bar_rules::chip_place;
use super::head_gaps::{first_fault, level, Gaps, GAPS};
use crate::driver::Admin;

/// The items the room is measured on: a saved article (Discard, Delete, Save) and a new one (Cancel, Save).
const ITEMS: [&str; 2] = ["/admin/content/articles/1", "/admin/content/articles/new"];

/// The windows, and whether the details panel is open beside the page (up to 1199 px it slides over the page, so it takes no room there; the form keeps its width).
const WINDOWS: [(u32, bool); 10] =
    [(601, false), (768, false), (901, false), (901, true), (1024, true), (1100, true), (1101, false), (1101, true), (1200, true), (1440, true)];

/// What [`Room`] holds, read from the page. The width a button asks for is read with its growing taken away for a moment.
const ROOM: &str = "(() => { const q = s => document.querySelector(s), bar = q('[data-testid=action-bar]'), main = q('.main'), box = e => e.getBoundingClientRect();
  const b = box(bar), css = getComputedStyle(bar), from = b.left + parseFloat(css.paddingLeft), to = b.right - parseFloat(css.paddingRight);
  const buttons = [...bar.querySelectorAll('.page-actions button')].filter(e => e.getClientRects().length), boxes = buttons.map(box);
  const title = q('[data-testid=page-title]'), over = boxes.flatMap((x, i) => boxes.slice(i + 1).map(y => Math.min(x.right, y.right) - Math.max(x.left, y.left) > 1 ? Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top) : 0));
  const row = [...bar.querySelectorAll('.page-actions > :is(.btn:not(.icon-btn), .split-btn)')], wide = row.map(e => box(e).width);
  row.forEach(e => e.style.setProperty('flex', 'none', 'important')); const asks = row.map(e => box(e).width); row.forEach(e => e.style.removeProperty('flex'));
  const tops = [...new Set(boxes.map(x => Math.round((x.top + x.bottom) / 2)))], [t, s] = ['title', 'slug'].map(f => box(q(`[data-testid=field-${f}]`))), head = q('[data-testid=app-header]');
  return JSON.stringify({ room: to - from, sideways: main.scrollWidth - main.clientWidth, past: Math.max(...boxes.map(x => Math.max(from - x.left, x.right - to))),
    title_cut: title.scrollHeight > title.clientHeight + 1 || title.scrollWidth > title.clientWidth + 1, over: Math.max(0, ...over), lines: tops.length,
    under: Math.min(...boxes.map(x => x.top)) >= box(q('.page-head .title-row')).bottom - 1, apart: boxes.at(-1).left - boxes.at(-2).right, starts: Math.min(...boxes.map(x => x.left)) - from, ends: to - Math.max(...boxes.map(x => x.right)),
    stretched: Math.max(...wide.map((w, i) => w - asks[i])), header: head.scrollWidth - head.clientWidth, fields: Math.abs(t.left - s.left) <= 1 ? 0 : Math.abs(t.top - s.top),
    chip: (() => { const c = q('[data-testid=save-state]'), r = box(c), h = box(title); return [r.top, r.bottom, r.left, h.top, h.bottom, h.left, h.right, Math.round(h.height / parseFloat(getComputedStyle(title).lineHeight)),
      parseFloat(getComputedStyle(c).minWidth), box(c.parentElement).width]; })() }); })()";

/// The head and what shares its room, in pixels.
#[derive(serde::Deserialize, Clone)]
struct Room {
    /// The width inside the head.
    room: f64,
    /// How far the page scrolls sideways, and the most a button reaches past an edge of the head.
    sideways: f64,
    past: f64,
    title_cut: bool,
    /// The most two buttons lie over each other, and the rows they take.
    over: f64,
    lines: usize,
    /// Do the buttons stand under the title, how far is the panel toggle from Save, how far from the head's two edges do the buttons start and
    /// end, and how much wider than its words is one?
    under: bool,
    apart: f64,
    starts: f64,
    ends: f64,
    stretched: f64,
    /// How far the bar at the top of the window is wider than the window.
    header: f64,
    /// How far apart the boxes of Title and Slug start when they stand side by side (0 when one is under the other).
    fields: f64,
    /// Where the state chip stands, as [`chip_place`] reads it.
    chip: [f64; 10],
}

/// The head has room for all it holds, and what it holds is in order; the first fault found is the answer.
fn roomy(at: &str, r: &Room) -> Result<(), String> {
    let faults = [
        (r.sideways > 0.5 || r.past > 1.0, format!("the head is wider than the page (it scrolls {:.0}px sideways, a button reaches {:.0}px past the edge)", r.sideways, r.past)),
        (r.title_cut, "the title is cut off".to_string()),
        (r.over > 1.0, "two buttons of the head lie over each other".to_string()),
        (r.lines > 1, format!("the buttons take {} rows in {:.0}px", r.lines, r.room)),
        (!r.under && r.ends.abs() > 1.5, format!("the last button ends {:.0}px from the edge of the head", r.ends)),
        (r.under && r.starts > 1.5, format!("the row under the title starts {:.0}px from the edge of the head", r.starts)),
        (r.under && r.apart > 12.0, format!("the panel button stands alone, {:.0}px from Save", r.apart)),
        (r.under && r.stretched > 1.0, format!("a button under the title is {:.0}px wider than its words ask for", r.stretched)),
        (r.header > 0.5, format!("the bar at the top is {:.0}px wider than the window", r.header)),
        (r.fields > 1.0, format!("the boxes of Title and Slug, side by side, start {:.0}px apart", r.fields)),
    ];
    first_fault(at, faults)
}

/// With a title of several lines, as an item may have, the height of the head and the room the page keeps above what it scrolls to.
const COVER: &str = "(() => { document.querySelector('[data-testid=page-title] > span').textContent = 'Getting started with headless content for every team of a house with many desks';
  return [document.querySelector('[data-testid=action-bar]').getBoundingClientRect().height, parseFloat(getComputedStyle(document.querySelector('.main')).scrollPaddingTop)]; })()";

/// A field the keyboard reaches stops below the head, never under it (WCAG 2.4.11).
fn uncovered(at: &str, [height, padding]: [f64; 2]) -> Result<(), String> {
    if height > padding {
        return Err(format!("{at}: the head is {height:.0}px high and the page keeps {padding:.0}px for it, so a field the keyboard reaches is under it"));
    }
    Ok(())
}

/// Open or close the details panel with the button of the head.
async fn panel(a: &Admin, open: bool) -> Result<(), String> {
    let shown = "document.querySelector('[data-testid=toggle-aside]').classList.contains('active')";
    if a.eval::<bool>(shown).await? != open {
        a.click("[data-testid=toggle-aside]").await?;
        a.wait_until("the details panel", &format!("{shown} === {open}")).await?;
    }
    a.settled().await
}

/// The head of a saved and of a new item at each of [`WINDOWS`]; the panel is closed again at the end.
pub(super) async fn has_room(a: &Admin) -> Result<(), String> {
    let mut done = Ok(());
    'all: for (width, open) in WINDOWS {
        a.resize(width, 900).await?;
        for path in ITEMS {
            a.goto(path).await?;
            a.wait("[data-testid=save]").await?;
            panel(a, open).await?;
            let text: String = a.eval(ROOM).await?;
            let measured: Room = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}: {text}"))?;
            if let Some(file) = crate::env::review_shot(&format!("item-head-room-{}-{width}{}", path.rsplit('/').next().unwrap_or(""), if open { "-panel" } else { "" })) {
                a.screenshot(&file).await?;
            }
            let at = format!("{path} at {width}px{}", if open { " with the details panel" } else { "" });
            let gaps = if path.ends_with("/1") { Some(serde_json::from_str::<Gaps>(&a.eval::<String>(GAPS).await?).map_err(|e| format!("{at}: {e}"))?) } else { None };
            done = match roomy(&at, &measured).and_then(|()| chip_place(&at, measured.chip)).and_then(|()| gaps.map_or(Ok(()), |g| level(&at, &g))) {
                Ok(()) => uncovered(&at, a.eval(COVER).await?),
                fault => fault,
            };
            if done.is_err() {
                break 'all;
            }
        }
    }
    a.resize(1440, 900).await?;
    panel(a, false).await?;
    done?;
    // The single item, whose form has no rail, so its head is the narrowest with the buttons beside the title.
    a.goto("/admin/content/site_settings").await?;
    a.wait("[data-testid=save]").await?;
    uncovered("/admin/content/site_settings at 1440px", a.eval(COVER).await?)
}

// The closest tests are the ones of `form_bar_rules.rs` (limits of the same bar without a browser); that file holds the rules of the phone and
// the wide window and has no room for these within 300 lines.
#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: Room =
        Room { room: 453.0, sideways: 0.0, past: 0.0, title_cut: false, over: 0.0, lines: 1, under: true, apart: 8.0, starts: 0.0, ends: 130.0, stretched: 0.0, header: 0.0, fields: 0.0, chip: [0.0; 10] };

    #[test]
    fn a_head_without_room_for_what_it_holds_is_a_fault() {
        assert_eq!(roomy("at 901px", &GOOD), Ok(()));
        let says = |r: Room, why: &str| {
            let err = roomy("at 901px", &r).unwrap_err();
            assert!(err.contains(why), "{err}");
        };
        says(Room { sideways: 160.0, ..GOOD }, "wider than the page");
        says(Room { past: 40.0, ..GOOD }, "40px past");
        says(Room { title_cut: true, ..GOOD }, "title is cut off");
        says(Room { over: 12.0, ..GOOD }, "over each other");
        says(Room { lines: 2, ..GOOD }, "take 2 rows");
        says(Room { starts: 80.0, ..GOOD }, "starts 80px");
        says(Room { under: false, ends: 14.0, ..GOOD }, "ends 14px");
        says(Room { apart: 380.0, ..GOOD }, "380px from Save");
        says(Room { stretched: 90.0, ..GOOD }, "90px wider");
        says(Room { header: 57.0, ..GOOD }, "57px wider than the window");
        says(Room { fields: 18.0, ..GOOD }, "18px apart");
    }

    #[test]
    fn a_row_beside_the_title_has_its_own_limits() {
        assert_eq!(roomy("at 1440px", &Room { room: 1112.0, under: false, starts: 700.0, ends: 0.0, stretched: 60.0, ..GOOD }), Ok(()));
    }

    #[test]
    fn a_head_higher_than_the_room_the_page_keeps_for_it_is_a_fault() {
        assert_eq!(uncovered("at 1101px", [150.0, 160.0]), Ok(()));
        assert!(uncovered("at 1101px", [150.0, 112.0]).unwrap_err().contains("150px high and the page keeps 112px"));
    }
}
