//! Issue #276: the item page has one compact header. The breadcrumb above the title (there is no "Back to" link), the title on one row with
//! Cancel, Delete, Save and the button of the details panel, in that order; the description is a tooltip, not a line; the header is under
//! 100 px on a desktop; on a phone the actions are on the first screen; the same on every item page; and the header stays at the top while
//! the form scrolls.

use crate::driver::Admin;
use crate::report::Report;
use super::form_bar_rules::{chip_place, same_edge};
use super::{head_chip, head_room};

crate::steps::auto_step!("item-header", 396, |c, r| {
    if let Some(admin) = c.admin {
        item_header(admin, c.base, r).await;
    }
});

/// The item pages: an article, an author, a new article and the single-item collection.
const PAGES: [&str; 4] = [
    "/admin/content/articles/1",
    "/admin/content/authors/1",
    "/admin/content/articles/new",
    "/admin/content/site_settings",
];

/// What the header looks like: its height from the top of the breadcrumb to the bottom of the bar, whether the title and every button
/// share one row, the left edges of the buttons in order, whether a "Back to" link or a description line is there, how far the bar is
/// from the top of the page area and the widest right edge of a button.
const LOOK: &str = "(() => { const q = s => document.querySelector(s), m = q('.main').getBoundingClientRect();
  const bar = q('[data-testid=action-bar]').getBoundingClientRect(), crumbs = q('[data-testid=breadcrumbs]').getBoundingClientRect();
  const ids = ['discard-changes', 'cancel-item', 'delete-item', 'save', 'toggle-aside'].filter(i => q('[data-testid=' + i + ']'));
  const boxes = ids.map(i => q('[data-testid=' + i + ']').getBoundingClientRect());
  const title = q('[data-testid=page-title]').getBoundingClientRect(), mid = r => (r.top + r.bottom) / 2;
  return JSON.stringify({ height: bar.bottom - crumbs.top, bar_bottom: bar.bottom, ids,
    one_row: boxes.every(b => Math.abs(mid(b) - mid(title)) < 24),
    lefts: boxes.map(b => b.left), right: Math.max(...boxes.map(b => b.right)), bottom: Math.max(...boxes.map(b => b.bottom)),
    back: !!q('[data-testid=back-link]'), subtitle: !!q('.page-head .subtitle'), gap: bar.top - m.top, tall: Math.min(...boxes.map(b => b.height)),
    save_title: q('[data-testid=save]')?.title ?? '', save_disabled: !!q('[data-testid=save]')?.disabled,
    save: (() => { const s = q('[data-testid=save]'), x = q('[data-testid=save-more]'); if (!x) return null;
      const a = s.getBoundingClientRect(), b = x.getBoundingClientRect();
      const probe = document.createElement('i'); probe.style.background = 'var(--primary)'; document.body.append(probe); const blue = getComputedStyle(probe).backgroundColor; probe.style.background = 'var(--page)'; const page = getComputedStyle(probe).backgroundColor; probe.remove();
      // Paler than the enabled blue and plainly disabled: grey, with words at 4.5:1 or more (the #269 review: the pale blue Save read as enabled).
      const rgb = c => { const n = (c.match(/[\\d.]+/g) || []).map(Number); return c.startsWith('color(') ? n.slice(0, 3).map(v => v * 255) : n.slice(0, 3); };
      const sum = c => c[0] + c[1] + c[2], lum = c => { const f = v => { v /= 255; return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }; return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]); };
      const bg = rgb(getComputedStyle(s).backgroundColor), ink = rgb(getComputedStyle(s).color), still = bg[2] - bg[0] > 25;
      const l1 = Math.max(lum(bg), lum(ink)), l2 = Math.min(lum(bg), lum(ink)), readable = (l1 + 0.05) / (l2 + 0.05) >= 4.5;
      // Paler: nearer the page than the enabled blue is (a higher sum of the three channels in the light theme), still blue, and readable.
      const paler = !s.disabled || (Math.abs(sum(bg) - sum(rgb(page))) < Math.abs(sum(rgb(blue)) - sum(rgb(page))) - 30 && readable);
      return [Math.abs(b.left - a.right), s.classList.contains('btn-filled') === x.classList.contains('btn-filled') ? 1 : 0, paler ? 1 : 0]; })(),
    chip: (() => { const c = q('[data-testid=save-state]'); if (!c) return null; const r = c.getBoundingClientRect(), t = title;
      const lines = Math.round(t.height / parseFloat(getComputedStyle(q('[data-testid=page-title]')).lineHeight));
      return [r.top, r.bottom, r.left, t.top, t.bottom, t.left, t.right, lines, parseFloat(getComputedStyle(c).minWidth), c.parentElement.getBoundingClientRect().width]; })() }); })()";

#[derive(serde::Deserialize, Debug)]
struct Look {
    height: f64,
    /// The bottom of the bar, under its last row of buttons.
    bar_bottom: f64,
    ids: Vec<String>,
    one_row: bool,
    lefts: Vec<f64>,
    right: f64,
    bottom: f64,
    back: bool,
    subtitle: bool,
    tall: f64,
    /// Save's tooltip and whether it is disabled: an idle saved item says why (issue #979).
    save_title: String,
    save_disabled: bool,
    /// Save and its arrow: the gap between them, 1 when both have one style, 1 when Save, while disabled, is paler than the enabled blue (issues #267, #437).
    save: Option<[f64; 3]>,
    /// The state chip's top, bottom and left, then the title's top, bottom, left and right, the title's lines, the least width of the chip's place and the width of its row.
    chip: Option<[f64; 10]>,
}

async fn look(a: &Admin, path: &str) -> Result<Look, String> {
    a.goto(path).await?;
    a.wait("[data-testid=action-bar]").await?;
    a.wait("[data-testid=save]").await?;
    a.frames(3).await?;
    let text: String = a.eval(LOOK).await?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}: {text}"))
}

/// The same header on every item page: no back link and no description line, one row, the buttons in order, and (on a page that has
/// them) Cancel, Delete, Save and the panel button left to right.
fn judge(path: &str, l: &Look, desktop: bool, width: f64, height: f64) -> Result<(), String> {
    if l.back || l.subtitle {
        return Err(format!(
            "{path}: the header still has a back link ({}) or a description line ({})",
            l.back, l.subtitle
        ));
    }
    // An item as it was saved has nothing to cancel: the breadcrumb is the one way back (issue #341); a new item keeps Cancel.
    if path.ends_with("/new") != l.ids.iter().any(|i| i == "cancel-item") {
        return Err(format!("{path}: Cancel shows {} with nothing to cancel, or a new item has none: {:?}", !path.ends_with("/new"), l.ids));
    }
    if desktop && !l.one_row {
        return Err(format!(
            "{path}: the title and the buttons are not on one row: {l:?}"
        ));
    }
    if l.ids.last().map(String::as_str) != Some("toggle-aside")
        || l.ids.iter().position(|i| i == "save").is_none()
    {
        return Err(format!("{path}: the buttons are {:?}", l.ids));
    }
    if l.lefts.windows(2).any(|w| w[0] >= w[1]) {
        return Err(format!(
            "{path}: the buttons are not in order {:?}: {:?}",
            l.ids, l.lefts
        ));
    }
    if desktop && l.height >= 100.0 {
        return Err(format!(
            "{path}: the header is {:.0}px high, not under 100",
            l.height
        ));
    }
    if l.right > width + 0.5 || l.bottom > height {
        return Err(format!(
            "{path}: a button is off the first screen (right {:.0}, bottom {:.0})",
            l.right, l.bottom
        ));
    }
    if l.save_disabled && l.save_title != "Nothing to save" {
        return Err(format!("{path}: Save is disabled and its tooltip says {:?}, not \"Nothing to save\"", l.save_title));
    }
    parts(path, l, desktop)?;
    if !desktop && l.tall < 44.0 {
        return Err(format!(
            "{path}: a button is {:.0}px high, under 44",
            l.tall
        ));
    }
    Ok(())
}

/// Save and its arrow are one joined button of one style on every page, Save, while nothing is waiting, a grey disabled button with readable words; on a phone the state chip stays
/// under the title, in its own line at the title's left edge, so the title keeps its width at the first change (issue #707).
fn parts(path: &str, l: &Look, desktop: bool) -> Result<(), String> {
    if let Some([gap, same, paler]) = l.save {
        if gap > 1.5 || same < 1.0 || paler < 1.0 {
            return Err(format!("{path}: Save and its arrow are not one joined button of one style (gap {gap:.1}px, same style {same}, paler when disabled {paler})"));
        }
    }
    // On a phone the bar ends just under its buttons: no empty band (issue #267). The padding is 10 px, the band was about 65 px.
    if !desktop {
        super::form_bar_rules::ends_under_buttons(path, l.bar_bottom - l.bottom)?;
    }
    if let Some(c) = l.chip {
        chip_place(path, c)?;
    }
    Ok(())
}

/// The first button of a new item and of a saved item starts at one edge on a phone, where the row starts at the head's left edge; on a wide
/// window the row ends at the panel button, so its right edge is the shared one (issue #979).
fn shared_edge(at: &str, desktop: bool, new: &Look, saved: &Look) -> Result<(), String> {
    same_edge(at, new.lefts[0], saved.lefts[0])?;
    if desktop {
        same_edge(at, new.right, saved.right)?;
    }
    Ok(())
}

/// The head's height and the title's top before and after the first change on a saved item: nothing moves (issue #363, #979). A change
/// makes the chip say "1 unsaved change", so a chip that grew would push itself under the title.
const HEAD: &str = "(() => [document.querySelector('[data-testid=action-bar]').getBoundingClientRect().height, document.querySelector('[data-testid=page-title]').getBoundingClientRect().top, document.querySelector('[data-testid=save-state]').getBoundingClientRect().width])()";

async fn first_change_moves_nothing(a: &Admin, at: &str) -> Result<(), String> {
    a.goto(PAGES[0]).await?;
    a.wait("[data-testid=field-title]").await?;
    a.frames(3).await?;
    let before: [f64; 3] = a.eval(HEAD).await?;
    a.click("[data-testid=field-title]").await?;
    a.insert_text(" 12").await?;
    a.frames(3).await?;
    let after: [f64; 3] = a.eval(HEAD).await?;
    super::form_bar_rules::nothing_moved(at, before, after)
}

/// A picture of the new and the saved item head, when the run names a folder for pictures.
async fn shots(a: &Admin, width: u32) -> Result<(), String> {
    for (name, path) in [("new", PAGES[2]), ("saved", PAGES[0])] {
        if let Some(file) = crate::env::review_shot(&format!("item-head-{name}-{width}")) {
            a.goto(path).await?;
            a.wait("[data-testid=save]").await?;
            a.settled().await?;
            a.screenshot(&file).await?;
        }
    }
    Ok(())
}

/// The header at the top while the form scrolls: the bar's top stays where it is.
async fn sticky(a: &Admin) -> Result<f64, String> {
    a.goto(PAGES[0]).await?;
    a.wait("[data-testid=action-bar]").await?;
    a.eval::<bool>(
        "(() => { document.querySelector('.main').scrollTop = 100000; return true; })()",
    )
    .await?;
    a.frames(3).await?;
    let gap: f64 = a
        .eval("(() => document.querySelector('[data-testid=action-bar]').getBoundingClientRect().top - document.querySelector('.main').getBoundingClientRect().top)()")
        .await?;
    let scrolled: f64 = a.eval("document.querySelector('.main').scrollTop").await?;
    if scrolled < 20.0 || !(-1.0..=4.0).contains(&gap) {
        return Err(format!(
            "after scrolling {scrolled}px the header is {gap}px from the top"
        ));
    }
    Ok(scrolled)
}

/// A single-item collection has Discard changes too (#442, review of #366): a changed single item is put back to its saved text.
async fn single_discard(a: &Admin) -> Result<(), String> {
    const TAGLINE: &str = "[data-testid=field-tagline]";
    const DISCARD: &str = "[data-testid=discard-changes]";
    const VALUE: &str = "document.querySelector('[data-testid=field-tagline]').value";
    a.goto(PAGES[3]).await?;
    a.wait(TAGLINE).await?;
    a.wait("[data-testid=save]").await?;
    a.frames(3).await?;
    let saved: String = a.eval(VALUE).await?;
    if !a.eval::<bool>(&format!("document.querySelector({DISCARD:?})?.disabled === true")).await? {
        return Err("the single item has no disabled Discard changes while nothing changed".into());
    }
    a.set_value(TAGLINE, &format!("{saved} edited")).await?;
    a.wait_until("Discard changes enabled", &format!("document.querySelector({DISCARD:?})?.disabled === false")).await?;
    a.click(DISCARD).await?;
    a.wait_until("the saved tagline back", &format!("{VALUE} === {saved:?}")).await
}

async fn look_everywhere(a: &Admin, base: &str) -> Result<String, String> {
    let mut heights = vec![];
    a.resize(1440, 900).await?;
    let mut ends = vec![];
    for path in PAGES {
        let l = look(a, path).await?;
        judge(path, &l, true, 1440.0, 900.0)?;
        heights.push(l.height.round() as i64);
        ends.push(l);
    }
    // The chip has its full width in every state, and the demo title still leaves it room on its line (issue #1023).
    if ends[0].chip.is_none_or(|c| c[2] < c[6]) {
        return Err(format!("at 1440x900: the state chip is not beside the title of {}: {:?}", PAGES[0], ends[0].chip));
    }
    shared_edge("at 1440x900", true, &ends[2], &ends[0])?;
    shots(a, 1440).await?;
    // A window low enough for the form to scroll: the demo article fits 900 px since its author stands beside its slug (issue #341).
    a.resize(1440, 600).await?;
    sticky(a).await?;
    a.resize(390, 844).await?;
    let mut ends = vec![];
    for path in PAGES {
        let l = look(a, path).await?;
        judge(path, &l, false, 390.0, 844.0)?;
        ends.push(l);
    }
    shared_edge("at 390x844", false, &ends[2], &ends[0])?;
    shots(a, 390).await?;
    let scrolled = sticky(a).await?;
    for (width, height) in [(390, 844), (601, 900), (768, 900), (901, 900), (1440, 900)] {
        a.resize(width, height).await?;
        first_change_moves_nothing(a, &format!("at {width}x{height}")).await?;
    }
    head_room::has_room(a).await?;
    let languages = head_chip::in_every_language(base).await?;
    a.resize(1280, 800).await?;
    single_discard(a).await?;
    Ok(format!(
        "on four item pages (an article, an author, a new article, the single-item collection) the header is one row (title, then Cancel on a new item only, Delete, Save and the panel button in order) under the breadcrumb, with no back link and no description line, {heights:?} px high at 1440; at 390 the buttons are on the first screen and at least 44 px high; a new item and a saved one start their row of buttons at one left edge at both sizes (and end at one right edge at 1440) and the state chip stands beside a title of one line at both sizes; the head does not move at the first change at 390, 601, 768, 901 and 1440; from 601 to 1440 px, with the details panel open too, no button leaves the head or is stretched under the title, the panel button stands beside Save, a field the keyboard reaches stops below the head, the title is whole, Title and Slug line up, every label stands the same gap above its box and the rows are one gap apart, the Body strip ends at the edge of the boxes above it, the form keeps 480 px and its breadcrumb whole beside the open panel, and the bar at the top fits the window; in {languages} languages the chip shows each of its texts (or, in a narrow place, its short word) whole in a pill as wide as the words, at one place in the row, and the idle Save says why in that language; the header stays at the top after scrolling the form {scrolled:.0} px, at both sizes"
    ))
}

pub async fn item_header(a: &Admin, base: &str, r: &mut Report) {
    match look_everywhere(a, base).await {
        Ok(d) => r.record("item-header", true, d),
        Err(e) => {
            let _ = a.resize(1280, 800).await;
            r.record("item-header", false, format!("{e} (at {})", a.path().await));
        }
    }
}
