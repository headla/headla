//! Issue #277: the item form shows what changed before saving. An untouched form has no marker, no count and a Save that is disabled; an
//! edited field gets a marker and the header says "Unsaved changes" with the count; a field put back to its saved text loses its marker (and
//! with the last one the count and the enabled Save go); "Discard changes" puts the saved text back. The toolbar does not move when the
//! first change is made (issue #363: at 1440, 1024 and 390 px the bar, the title, the fields and the state chip keep their place), "Discard
//! changes" is drawn at every width (disabled and readable while nothing changed, one height with Delete and Save, issue #442), and both halves of the Save split button share one look and one enabled state.
//! The buttons end at the right edge of the bar beside the title, start at its left edge in a row under it, and start at the head's left edge on a phone (issue #979), and the head on a phone is short (issue #442).
//! On a phone the bar ends just under its buttons while nothing changed (issue #369: no empty band kept for the hidden "Discard changes");
//! since the bar does not move at the first change, it ends there in the changed state too.

use crate::driver::Admin;
use super::form_bar_rules::{discard_with_form_actions, ends_under_buttons, one_height, readable_and_compact, row_place, tab_follows_screen};
use crate::report::Report;

crate::steps::auto_step!("form-changes", 395, |c, r| {
    if let Some(admin) = c.admin {
        form_changes(admin, r).await;
    }
});

const TITLE: &str = "[data-testid=field-title]";
const SLUG: &str = "[data-testid=field-slug]";

/// What the form says now: which of the title and the slug are marked, the state chip's words (the count of changes, or "Saved"),
/// whether Save is disabled, whether "Discard changes" is shown; joined with `|`.
const STATE: &str = "(() => { const q = s => document.querySelector(s);
  const marked = f => !!q('[data-testid=field-box-' + f + ']')?.dataset.changed;
  return [marked('title'), marked('slug'), q('[data-testid=save-state]')?.innerText.trim() ?? '', q('[data-testid=save]')?.disabled,
          !q('[data-testid=discard-changes]')?.disabled, document.querySelectorAll('[data-changed]').length].join('|'); })()";

async fn state(a: &Admin) -> Result<String, String> {
    a.frames(3).await?;
    a.eval(STATE).await
}

async fn expect(a: &Admin, want: &str, what: &str) -> Result<(), String> {
    let got = state(a).await?;
    if got == want {
        Ok(())
    } else {
        Err(format!("{what}: the form says {got:?} (title marked|slug marked|state chip|Save disabled|Discard shown|marked fields), not {want:?}"))
    }
}

async fn run(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles/1").await?;
    a.wait_until(
        "the title",
        &format!("(document.querySelector('{TITLE}')?.value ?? '') !== ''"),
    )
    .await?;
    let (title, slug): (String, String) = (
        a.eval(&format!("document.querySelector('{TITLE}').value"))
            .await?,
        a.eval(&format!("document.querySelector('{SLUG}').value"))
            .await?,
    );
    expect(a, "false|false|Saved|true|false|0", "an untouched form").await?;
    a.set_value(TITLE, &format!("{title} edited")).await?;
    expect(a, "true|false|1 unsaved change|false|true|1", "one field edited").await?;
    a.set_value(SLUG, &format!("{slug}-edited")).await?;
    expect(a, "true|true|2 unsaved changes|false|true|2", "two fields edited").await?;
    a.set_value(TITLE, &title).await?;
    expect(a, "false|true|1 unsaved change|false|true|1", "the title put back").await?;
    a.set_value(SLUG, &slug).await?;
    expect(a, "false|false|Saved|true|false|0", "both put back").await?;
    a.set_value(TITLE, &format!("{title} again")).await?;
    expect(a, "true|false|1 unsaved change|false|true|1", "edited again").await?;
    a.click("[data-testid=discard-changes]").await?;
    expect(a, "false|false|Saved|true|false|0", "after Discard changes").await?;
    let back: String = a
        .eval(&format!("document.querySelector('{TITLE}').value"))
        .await?;
    if back != title {
        return Err(format!(
            "Discard changes left the title as {back:?}, not {title:?}"
        ));
    }
    looks(a).await?;
    Ok("an untouched article is Saved with no marker and Save disabled; editing the title and the slug marks each and the chip counts 1 unsaved change, then 2 unsaved changes; putting a field back took its marker and the count down, and the last one made Save disabled again; Discard changes put the saved title back; at 1440, 1024 and 390 px the bar, the title, the slug, the state chip and Delete keep their place on the first change, Discard changes is drawn at 1440, 1024 and 390 px, disabled and readable until then, one height with Delete and Save, the row ends at the right edge on a wide window, at 390 px the bar ends just under its buttons and stays short, and both halves of Save are alike and joined".into())
}

/// What the toolbar is: the boxes of the bar, the title, the two fields and the state chip (top-bottom in pixels), the looks of Save,
/// its menu half and Discard changes, Delete's place, the gap between the halves of Save, whether the title is cut, and whether the
/// two halves are disabled.
const BAR: &str = "(() => { const q = s => document.querySelector(s);
  const dsel = '[data-testid=discard-changes]';
  const idOf = e => e.dataset.testid || e.querySelector('[data-testid]')?.dataset.testid || '';
  const rect = s => q(s)?.getBoundingClientRect() ?? null;
  const box = s => { const b = rect(s); return b ? [b.top, b.bottom].map(Math.round).join('-') : 'none'; };
  const left = s => { const b = rect(s); return b ? Math.round(b.left) : -1; };
  const look = s => { const e = q(s); if (!e) return 'none'; const c = getComputedStyle(e);
    return [c.backgroundColor, c.borderTopColor, c.color, c.borderTopWidth, Math.round(e.getBoundingClientRect().height)].join(' '); };
  const save = rect('[data-testid=save]'), more = rect('[data-testid=save-more]'), title = q('[data-testid=page-title]');
  return JSON.stringify({ bar: box('[data-testid=action-bar]'), page: box('[data-testid=page-title]'), slug: box('[data-testid=field-slug]'),
    chip: box('[data-testid=save-state]'), chipText: q('[data-testid=save-state]')?.innerText.trim() ?? '',
    save: look('[data-testid=save]'), more: look('[data-testid=save-more]'), discard: look(dsel),
    discardVis: q(dsel) ? getComputedStyle(q(dsel)).visibility : 'none', discardEnabled: q(dsel) ? !q(dsel).disabled : false,
    del: box('[data-testid=delete-item]'), delLeft: left('[data-testid=delete-item]'), band: (() => {
      const shown = [...document.querySelectorAll('[data-testid=action-bar] .page-actions button')]
        .filter(b => b.getClientRects().length && getComputedStyle(b).visibility !== 'hidden');
      return rect('[data-testid=action-bar]').bottom - Math.max(...shown.map(b => b.getBoundingClientRect().bottom)); })(),
    discardText: q(dsel)?.innerText.trim() ?? '',
    row: [...document.querySelectorAll('[data-testid=action-bar] .page-actions > *')].filter(e => e.getClientRects().length)
      .map(e => [e, e.getBoundingClientRect()]).sort(([, x], [, y]) => x.top - y.top || x.left - y.left)
      .map(([e, b], _, all) => (Math.abs(b.top - all[0][1].top) > 2 ? 'next line: ' : '')
        + idOf(e)),
    dom: [...document.querySelectorAll('[data-testid=action-bar] .page-actions > *')].filter(e => e.getClientRects().length).map(idOf),
    gap: save && more ? Math.round(more.left - save.right) : -1, fit: title ? title.scrollWidth <= title.clientWidth + 1 && title.scrollHeight <= title.clientHeight + 1 : false, titleWidth: title ? Math.round(title.getBoundingClientRect().width) : -1,
    disabled: [q('[data-testid=save]')?.disabled, q('[data-testid=save-more]')?.disabled],
    heights: ['discard-changes', 'delete-item', 'save', 'save-more'].map(id => { const b = rect('[data-testid=' + id + ']'); return b ? [Math.round(b.height * 2) / 2, Math.round((b.top + b.bottom) / 2)] : null; }),
    chipBeside: (() => { const c = rect('[data-testid=save-state]'), t = rect('[data-testid=page-title]'); return !!c && !!t && c.top < t.bottom && c.bottom > t.top; })(),
    barHeight: Math.round(rect('[data-testid=action-bar]')?.height ?? -1),
    gapRight: (() => { const bar = q('[data-testid=action-bar]'); const b = bar.getBoundingClientRect(); const edge = b.right - parseFloat(getComputedStyle(bar).paddingRight);
      const shown = [...document.querySelectorAll('[data-testid=action-bar] .page-actions button')].filter(x => x.getClientRects().length);
      return Math.round(edge - Math.max(...shown.map(x => x.getBoundingClientRect().right))); })(),
    gapLeft: Math.round(rect('[data-testid=discard-changes]')?.left - rect('[data-testid=action-bar]')?.left - parseFloat(getComputedStyle(q('[data-testid=action-bar]')).paddingLeft)),
    under: rect('[data-testid=save]')?.top >= title?.getBoundingClientRect().bottom - 1,
    discardContrast: (() => { const e = q(dsel); if (!e) return 0; const c = getComputedStyle(e);
      const lum = css => { const v = css.match(/[\\d.]+/g).slice(0, 3).map(n => { const x = n / 255; return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }); return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]; };
      const [hi, lo] = [lum(c.color), lum(c.backgroundColor)].sort((x, y) => y - x); return Math.round(((hi + 0.05) / (lo + 0.05)) * 10) / 10; })() }); })()";

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bar {
    bar: String,
    page: String,
    slug: String,
    chip: String,
    chip_text: String,
    save: String,
    more: String,
    discard: String,
    discard_vis: String,
    discard_enabled: bool,
    del: String,
    del_left: i64,
    /// From the lowest shown button of the bar to the bottom of the bar.
    band: f64,
    discard_text: String,
    /// The test ids of the shown parts of the button row, left to right.
    row: Vec<String>,
    /// The same parts in the order of the page, which is the order of the keyboard (issue #707).
    dom: Vec<String>,
    gap: i64,
    fit: bool,
    /// The width of the title's box: it must not change at the first change (issue #707).
    title_width: i64,
    disabled: Vec<Option<bool>>,
    /// Height and centre line of Discard changes, Delete, Save and its menu half (`null` when a button is missing).
    heights: Vec<Option<(f64, i64)>>,
        bar_height: i64,
    /// The free room between the last button and the right edge of the bar's content.
    gap_right: i64,
    /// The free room before the first button, and whether the buttons stand in a row under the title (issue #1023).
    gap_left: i64,
    under: bool,
    discard_contrast: f64,
}

async fn bar(a: &Admin) -> Result<Bar, String> {
    a.frames(3).await?;
    let text: String = a.eval(BAR).await?;
    serde_json::from_str(&text).map_err(|e| format!("{e}: {text}"))
}

/// At 1440, 1024 and 390 px: the untouched form has Save and its menu half alike, joined and disabled, and Discard changes drawn but
/// disabled and readable; the first change enables both, gives Discard changes its own border and fill, names the change in the state
/// chip, and moves nothing.
async fn looks(a: &Admin) -> Result<(), String> {
    for (w, h) in [(1440, 900), (1024, 768), (390, 844)] {
        a.resize(w, h).await?;
        a.goto("/admin/content/articles/1").await?;
        a.wait_until("the title", &format!("(document.querySelector('{TITLE}')?.value ?? '') !== ''")).await?;
        let clean = bar(a).await?;
        shot(a, &format!("form-saved-light-{w}")).await?;
        let at = format!("at {w}x{h}");
        saved_state(&at, w, &clean)?;
        let title: String = a.eval(&format!("document.querySelector('{TITLE}').value")).await?;
        a.set_value(TITLE, &format!("{title} looks")).await?;
        let dirty = bar(a).await?;
        shot(a, &format!("form-changed-light-{w}")).await?;
        changed_state(&at, w, &dirty)?;
        unmoved(&at, &clean, &dirty)?;
        hint_link_whole(a, &at).await?;
        a.click("[data-testid=discard-changes]").await?;
    }
    a.resize(1280, 800).await
}

/// The untouched form: Save halves alike, joined and disabled; Discard drawn, disabled, readable; one height; the bar short.
fn saved_state(at: &str, w: u32, clean: &Bar) -> Result<(), String> {
    let at = format!("{at}, saved");
    if clean.save != clean.more || clean.disabled != [Some(true), Some(true)] {
        return Err(format!("{at}: the halves of Save differ or are not disabled: {} / {} {:?}", clean.save, clean.more, clean.disabled));
    }
    // Drawn and disabled at every width, so the bar is the same on all and no gap stands before the first button (issues #707, #437).
    if clean.discard_vis != "visible" || clean.discard_enabled {
        return Err(format!("{at}: Discard changes is {} (enabled: {}), not visible and disabled", clean.discard_vis, clean.discard_enabled));
    }
    one_height(&at, &clean.heights)?;
    readable_and_compact(&at, clean.discard_contrast, clean.bar_height, if w < 600 { 150 } else if w < 1200 { 130 } else { 90 })?;
    // Beside the title the row ends at the right edge, under it the row starts at the left one; on a phone it starts at the head's left edge (issue #979, checked by `item-header`).
    if w >= 600 {
        row_place(&at, clean.under, clean.gap_left, clean.gap_right)?;
    }
    discard_with_form_actions(&at, &clean.discard_text, &clean.row)?;
    if w < 600 {
        ends_under_buttons(&at, clean.band)?;
    }
    joined(&at, clean.gap)
}

/// After the first change: both halves enabled, the chip counts it, Discard has its border and its place, the buttons keep one height.
fn changed_state(at: &str, w: u32, dirty: &Bar) -> Result<(), String> {
    let at = format!("{at}, changed");
    if dirty.save != dirty.more || dirty.disabled != [Some(false), Some(false)] {
        return Err(format!("{at}: the halves of Save differ or are disabled: {} / {} {:?}", dirty.save, dirty.more, dirty.disabled));
    }
    if dirty.chip_text != "1 unsaved change" {
        return Err(format!("{at}: the state chip says {:?}, not \"1 unsaved change\"", dirty.chip_text));
    }
    if dirty.discard_vis != "visible" || !dirty.discard.contains(" 1px ") {
        return Err(format!("{at}: Discard changes is {} with the look {}: no border", dirty.discard_vis, dirty.discard));
    }
    discard_with_form_actions(&at, &dirty.discard_text, &dirty.row)?;
    one_height(&at, &dirty.heights)?;
    if w >= 600 {
        row_place(&at, dirty.under, dirty.gap_left, dirty.gap_right)?;
    }
    tab_follows_screen(&at, &dirty.dom, &dirty.row)?;
    joined(&at, dirty.gap)
}

/// A gap of -1 means a half of Save is missing: that fails too, it is not "joined".
fn joined(at: &str, gap: i64) -> Result<(), String> {
    if !(0..=1).contains(&gap) {
        return Err(format!("{at}: the halves of Save are {gap} px apart (-1: a half is missing), not joined"));
    }
    Ok(())
}

/// The first change moves nothing, at every width: the title is whole and keeps its width, and the bar, title, slug, chip box and Delete
/// keep their place (issues #363, #707, #979: the chip has one width in every state).
fn unmoved(at: &str, clean: &Bar, dirty: &Bar) -> Result<(), String> {
    if !(clean.fit && dirty.fit) || clean.title_width != dirty.title_width {
        return Err(format!("{at}: the title is cut off (saved {}, changed {}) or changes its width at the first change ({} to {} px)", clean.fit, dirty.fit, clean.title_width, dirty.title_width));
    }
    if (clean.bar.as_str(), clean.page.as_str(), clean.slug.as_str(), clean.chip.as_str(), clean.del.as_str(), clean.del_left)
        != (dirty.bar.as_str(), dirty.page.as_str(), dirty.slug.as_str(), dirty.chip.as_str(), dirty.del.as_str(), dirty.del_left)
    {
        return Err(format!("{at}: the page moves on the first change: bar {} to {}, title {} to {}, slug {} to {}, chip {} to {}, Delete {} at {} to {} at {}",
            clean.bar, dirty.bar, clean.page, dirty.page, clean.slug, dirty.slug, clean.chip, dirty.chip, clean.del, clean.del_left, dirty.del, dirty.del_left));
    }
    Ok(())
}

/// A review picture of the form head (only when the run names a folder for them).
pub(crate) async fn shot(a: &Admin, name: &str) -> Result<(), String> {
    if let Some(file) = crate::env::review_shot(name) {
        a.mouse_away().await?;
        a.settled().await?;
        a.screenshot(&file).await?;
    }
    Ok(())
}

/// The hint link of the body stays on one line at every width (a link broken over two lines reads as two links).
async fn hint_link_whole(a: &Admin, at: &str) -> Result<(), String> {
    let one_line: bool = a.eval("(() => { const g = document.querySelector(\"[data-testid$='-guide']\"); return !!g && g.getClientRects().length === 1; })()").await?;
    if !one_line {
        return Err(format!("{at}: the hint link of the body (field-body-guide) is missing or broken over two lines"));
    }
    Ok(())
}

pub async fn form_changes(a: &Admin, r: &mut Report) {
    let result = run(a).await;
    let _ = a.resize(1280, 800).await;
    match result {
        Ok(d) => r.record("form-changes", true, d),
        Err(e) => r.record(
            "form-changes",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}
