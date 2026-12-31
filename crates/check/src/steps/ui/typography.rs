//! Issue #268: the admin's typography. The body is the person's system font with Inter after it, at 15 px, with no stylistic sets; tables
//! use tabular figures; Arabic draws with its bundled Noto fallback, which no other language loads; no font fails; and the
//! text does not move when Inter has loaded. The closest step is `languages` (`users/language.rs`), which picks a language from the
//! header menu the same way; this step measures the fonts, which `languages` does not, so it is a step of its own.

use crate::driver::Admin;
use crate::steps::users::language_left::{ended, english_again};
use crate::target::Target;

// The step this file defines: it carries its own `run` and runs in the browser after the language and the account steps.
crate::steps::auto_step!("typography", 405, |c, r| {
    let Some(a) = c.admin else {
        return r.record("typography", false, "needs the browser");
    };
    match run(a, c.target).await {
        Ok(detail) => r.record("typography", true, detail),
        Err(e) => r.record("typography", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The family names of the body, in the order of its stack, with the quotes taken off.
const FAMILIES: &str = r#"getComputedStyle(document.body).fontFamily.split(',').map(s => s.trim().replace(/^["']|["']$/g, ''))"#;

/// The English stack, as the names of `admin/styles/base/base.css` say it (`SYSTEM_STACK` in `crates/arch/tests/styles.rs`).
const ENGLISH: [&str; 7] = [
    "-apple-system",
    "BlinkMacSystemFont",
    "Segoe UI",
    "Roboto",
    "Inter",
    "Inter Fallback",
    "sans-serif",
];

/// The faces that are not loaded yet, or failed, in the page.
const FACES: &str = "[...document.fonts]";

/// Choose a language from the header menu and wait until the page carries it.
pub(crate) async fn pick(a: &Admin, tag: &str) -> Result<(), String> {
    a.click("[data-testid=language-menu]").await?;
    a.wait("[data-testid=language-menu-list]").await?;
    a.click(&format!("[data-testid=language-{tag}]")).await?;
    a.wait_until(
        &format!("the admin in {tag}"),
        &format!("document.documentElement.lang === '{tag}'"),
    )
    .await?;
    a.settled().await
}

/// The check, and the account without a language again however it ends: a language the account keeps, English too, wins over the one a
/// browser asks for, and a later step that opens a browser in Arabic saw an English page (issue #1847).
async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let seen = checked(a).await;
    ended(seen, english_again(a, t, &token).await)
}

async fn checked(a: &Admin) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=language-card]").await?;
    a.settled().await?;
    pick(a, "en").await?;
    let english = english(a).await?;
    let tables = tables(a).await?;
    let arabic = in_arabic(a).await?;
    let fit = rows_fit(a).await?;
    Ok(format!("{english}; {tables}; {arabic}; {fit}"))
}

/// The rows of the activity list at 390 and 1440 px in English and Arabic: each action chip lies inside its cell, keeps 8 px from
/// the preview button, and the button stays 16 px from the card's nearer edge (issue #268). The two toolbar buttons have one face and weight.
async fn rows_fit(a: &Admin) -> Result<String, String> {
    let mut checked = 0;
    for width in [390u32, 1440] {
        a.resize(width, 900).await?;
        for tag in ["en", "ar"] {
            a.goto("/admin/activity").await?;
            a.wait("[data-testid=activity-table]").await?;
            pick(a, tag).await?;
            a.wait("[data-testid=activity-table]").await?;
            let report: String = a.eval(ROWS_FIT).await?;
            if tag == "ar" {
                let same: String = a.eval(TOOLBAR_FACE).await?;
                if same != "same" {
                    return Err(format!("ar at {width} px: the toolbar labels differ: {same}"));
                }
            }
            if report.starts_with("bad") || report == "no rows" {
                return Err(format!("{tag} at {width} px: {report}"));
            }
            checked += report.trim_start_matches("ok ").parse::<usize>().unwrap_or(0);
        }
    }
    a.resize(1440, 900).await?;
    Ok(format!("{checked} activity rows: chips fit their cells, 8 px or more from the preview button, the button 16 px from the card"))
}

/// The two toolbar labels (Filter, Columns) have one family, size and weight: "same" or the two styles.
const TOOLBAR_FACE: &str = r#"(() => { const f = document.querySelector('[data-testid=activity-filters-toggle]'); const c = document.querySelector('[data-testid=columns-menu] .btn-label'); if (!f || !c) return 'missing'; const pick = (e) => { const s = getComputedStyle(e); return [s.fontFamily, s.fontWeight, s.fontSize].join(' '); }; const a = pick(f), b = pick(c); return a === b ? 'same' : a + ' | ' + b; })()"#;

/// The check of [`rows_fit`]: the answer is `ok <rows>`, `bad: <first rows>` or `no rows`.
const ROWS_FIT: &str = r#"(() => {
  const table = document.querySelector('[data-testid=activity-table]');
  if (!table) return 'no rows';
  const card = table.getBoundingClientRect();
  // The badge the row shows: a phone draws it under the date, a wide window in the Action column (issue #380).
  const shown = (r) => [...r.querySelectorAll('.dt-cell .badge')].find((b) => b.getClientRects().length > 0);
  const rows = [...table.querySelectorAll('.dt-body-row')].filter((r) => shown(r) && r.querySelector('[data-testid=row-preview]'));
  if (rows.length === 0) return 'no rows';
  const bad = [];
  for (const row of rows) {
    const chip = shown(row).getBoundingClientRect();
    const cell = shown(row).closest('.dt-cell').getBoundingClientRect();
    const eye = row.querySelector('[data-testid=row-preview]').getBoundingClientRect();
    const gap = Math.max(chip.left - eye.right, eye.left - chip.right);
    const inset = Math.min(eye.left - card.left, card.right - eye.right);
    const cut = chip.left < cell.left - 0.5 || chip.right > cell.right + 0.5;
    if (cut || gap < 8 || inset < 16 - 0.5) bad.push(`gap ${gap.toFixed(1)} inset ${inset.toFixed(1)} cut ${cut}`);
  }
  return bad.length ? 'bad: ' + bad.slice(0, 3).join('; ') : 'ok ' + rows.length;
})()"#;

/// The English body: the system stack with Inter after it, 15 px, no stylistic sets, no Noto face loaded, no face failed, and the
/// layout the same once Inter has loaded (the width of a line in Inter and in its fallback differ by less than 3 %).
async fn english(a: &Admin) -> Result<String, String> {
    let names: Vec<String> = a.eval(FAMILIES).await?;
    if names != ENGLISH {
        return Err(format!("the body font is {names:?}, not the system stack with Inter after it"));
    }
    let size: String = a.eval("getComputedStyle(document.body).fontSize").await?;
    if size != "15px" {
        return Err(format!("the body text is {size}, not 15px"));
    }
    let features: String = a.eval("getComputedStyle(document.body).fontFeatureSettings").await?;
    if features != "normal" {
        return Err(format!("the body has the font features {features}, not none"));
    }
    let failed: Vec<String> = a.eval(&format!("{FACES}.filter(f => f.status === 'error').map(f => f.family)")).await?;
    if !failed.is_empty() {
        return Err(format!("font faces failed to load: {failed:?}"));
    }
    let noto: usize = a.eval(&format!("{FACES}.filter(f => f.family.includes('Noto') && f.status === 'loaded').length")).await?;
    if noto > 0 {
        return Err("a Noto face loaded in English, where no text needs it".into());
    }
    Ok(match inter_widths(a).await? {
        Some((inter, fallback)) if (inter - fallback).abs() / inter < 0.03 => format!(
            "English: the system stack, 15 px, Inter's line width within {:.1} % of its fallback",
            (inter - fallback).abs() / inter * 100.0
        ),
        Some((inter, fallback)) => {
            return Err(format!(
                "Inter and its fallback differ in width: {inter:.1} px and {fallback:.1} px for the same line, so the text moves when Inter loads"
            ))
        }
        None => "English: the system stack, 15 px, no Noto face loaded (Inter is not used on this machine, so its width is not checked)".into(),
    })
}

/// The widths of one line in Inter and in Inter Fallback, once Inter has loaded; `None` while it has not (a system with one of the
/// system fonts never loads Inter).
async fn inter_widths(a: &Admin) -> Result<Option<(f64, f64)>, String> {
    let loaded: bool = a
        .eval(&format!("{FACES}.some(f => f.family.replace(/\"/g, '') === 'Inter' && f.status === 'loaded')"))
        .await?;
    if !loaded {
        return Ok(None);
    }
    // Measured in the page's own text (a hidden span of the body's text rendering), the way the layout measures it.
    let widths: Vec<f64> = a
        .eval(
            r#"(() => { const mk = (family) => { const s = document.createElement('span');
               s.textContent = 'Headla admin 0123456789, projects and articles';
               s.style.cssText = 'position:absolute;visibility:hidden;white-space:nowrap;font-size:15px;text-rendering:geometricPrecision;font-family:' + family;
               document.body.appendChild(s); const w = s.getBoundingClientRect().width; s.remove(); return w; };
               return [mk('"Inter"'), mk('"Inter Fallback"')]; })()"#,
        )
        .await?;
    let [inter, fallback] = widths[..] else {
        return Err("the page gave no widths".into());
    };
    Ok(Some((inter, fallback)))
}

/// The tables have tabular figures: a table of the admin and a data list (its grid of rows) use the same width for every digit.
async fn tables(a: &Admin) -> Result<String, String> {
    a.goto("/admin/tokens").await?;
    a.wait("[data-testid=tokens-table]").await?;
    let plain: bool = a
        .eval("getComputedStyle(document.querySelector('[data-testid=tokens-table]')).fontVariantNumeric.includes('tabular-nums')")
        .await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    let list: bool = a
        .eval("getComputedStyle(document.querySelector('.dt')).fontVariantNumeric.includes('tabular-nums')")
        .await?;
    if !plain || !list {
        return Err(format!("tabular figures: the table {plain}, the data list {list}"));
    }
    Ok("tables and data lists use tabular figures".into())
}

/// Arabic: the family names put its Noto face after the system fonts and before the generic one, the face loads for the text,
/// and the text does not move when it has loaded.
async fn in_arabic(a: &Admin) -> Result<String, String> {
    let (tag, family) = ("ar", "Noto Sans Arabic");
    a.goto("/admin/account").await?;
    a.wait("[data-testid=language-card]").await?;
    pick(a, tag).await?;
    let names: Vec<String> = a.eval(FAMILIES).await?;
    let at = names.iter().position(|n| n == family);
    let generic = names.iter().position(|n| n == "sans-serif");
    match (at, generic) {
        (Some(at), Some(generic)) if at < generic && names.iter().position(|n| n == "Inter").is_some_and(|i| i < at) => {}
        _ => return Err(format!("{tag}: the body font is {names:?}, without {family} before the generic family")),
    }
    a.wait_until(
        &format!("the {family} face for {tag}"),
        &format!("{FACES}.some(f => f.family.replace(/\"/g, '') === '{family}' && f.status === 'loaded')"),
    )
    .await?;
    let before: Vec<f64> = a.eval(HEADING).await?;
    a.frames(30).await?;
    let after: Vec<f64> = a.eval(HEADING).await?;
    if before != after {
        return Err(format!("{tag}: the heading moved when {family} loaded: {before:?} to {after:?}"));
    }
    small_capitals(a, tag).await?;
    Ok(format!("{tag}: {family} draws the text after the system fonts, loads on use, the heading does not move; its group labels are 13 px or more with no tracking"))
}

/// The group label of the sidebar in Arabic: 13 px or more and no letter spacing. At the Latin 11 px with tracking, its letters were too
/// small and pulled apart (issue 268).
async fn small_capitals(a: &Admin, tag: &str) -> Result<(), String> {
    let label: Option<(f64, String)> = a
        .eval(
            "(() => { const e = document.querySelector('.nav-group-head, .nav-section'); if (!e) return null; \
             const s = getComputedStyle(e); return [parseFloat(s.fontSize), s.letterSpacing]; })()",
        )
        .await?;
    match label {
        Some((size, spacing)) if size >= 13.0 && (spacing == "normal" || spacing == "0px") => Ok(()),
        Some((size, spacing)) => Err(format!("{tag}: the group label is {size} px with {spacing} letter spacing, not 13 px or more with none")),
        None => Err(format!("{tag}: no group label of the sidebar to measure")),
    }
}

/// The top, left, width and height of the page heading, and of the language card under it.
const HEADING: &str = "(() => { const h = document.querySelector('h1').getBoundingClientRect(); const c = document.querySelector('[data-testid=language-card]').getBoundingClientRect(); return [h.top, h.left, h.width, h.height, c.top, c.height]; })()";
