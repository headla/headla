//! Lists that stay put (issue #100; web.dev "Cumulative Layout Shift"; WCAG 2.2 SC 2.4.11, 2.5.8):
//!
//! * **shift**: every list page loads with a Cumulative Layout Shift of at most 0.1, measured by a
//!   `PerformanceObserver` for `layout-shift` that is in place before the page's own code runs,
//!   and every list card ends right after its rows (one card-height rule for every list, issue #341: no blank band
//!   between the last row and the footer; a list longer than the window scrolls inside the card);
//! * **sticky**: a wide list scrolled all the way to the right keeps its checkboxes inside the
//!   card, visible and clickable, the header's too.

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[
    crate::steps::StepInfo::new("shift", 220),
    crate::steps::StepInfo::new("sticky", 230),
];

/// The most layout shift a page may have (web.dev: 0.1 is "good").
const LIMIT: f64 = 0.1;

/// The lists: their page and the selector of one of their rows.
pub(super) const LISTS: [(&str, &str); 5] = [
    ("/admin/content/articles", "[data-testid=item-row]"),
    ("/admin/activity", "[data-testid=activity-row]"),
    ("/admin/users", "[data-testid=user-row]"),
    (
        "/admin/tokens",
        "[data-testid=token-row], [data-testid=empty-state]",
    ),
    (
        "/admin/jobs",
        "[data-testid=job-row], [data-testid=empty-state]",
    ),
];

/// Counts layout shifts of the page from the start, ignoring those right after a person's input.
const OBSERVE: &str = "window.__cls = 0; try { new PerformanceObserver(list => { for (const e of list.getEntries()) { if (!e.hadRecentInput) window.__cls += e.value; } }).observe({ type: 'layout-shift', buffered: true }); } catch (e) {}";

/// The blank band between the last row (or the empty message) and the footer (or the end of the card), in pixels; -1 when the card has
/// neither rows nor an empty message. A list longer than its card scrolls, so its band is negative.
const BLANK_BAND: &str = "(() => { const card = document.querySelector('[data-testid=table-card]'); if (!card) return -1; \
  const rows = card.querySelectorAll('.dt-body-row'); const last = rows.length ? rows[rows.length - 1] : card.querySelector('[data-testid=empty-state]'); \
  if (!last) return -1; const f = card.querySelector('.dt-footer'); \
  const end = f ? f.getBoundingClientRect().top : card.getBoundingClientRect().bottom - parseFloat(getComputedStyle(card).borderBottomWidth); \
  return Math.max(0, Math.round(end - last.getBoundingClientRect().bottom)); })()";

/// Open a list as a fresh page and measure it: (layout shift, blank band under the rows).
pub(super) async fn measure(a: &Admin, path: &str, row: &str) -> Result<(f64, i64), String> {
    a.goto(path).await?;
    let seen: bool = a
        .eval("PerformanceObserver.supportedEntryTypes.includes('layout-shift')")
        .await?;
    if !seen {
        return Err("this browser does not report layout shifts, so none could be measured".into());
    }
    a.wait("[data-testid=table-card]").await?;
    a.wait(row).await?;
    a.wait_until(
        "the rows to be in",
        "!document.querySelector('[data-testid=table-loading]')",
    )
    .await?;
    a.settled().await?;
    let shift: f64 = a.eval("window.__cls").await?;
    let band: i64 = a.eval(BLANK_BAND).await?;
    Ok((shift, band))
}

/// The layout shift of the components gallery page.
async fn gallery_shift(a: &Admin) -> Result<f64, String> {
    a.goto("/admin/components").await?;
    a.wait("[data-testid=gallery]").await?;
    a.settled().await?;
    a.eval("window.__cls").await
}

async fn shift(a: &Admin) -> Result<String, String> {
    a.resize(1440, 900).await?;
    let mut seen = vec![];
    let mut worst: f64 = 0.0;
    let mut bands = vec![];
    for (path, row) in LISTS {
        let (s, band) = measure(a, path, row).await?;
        worst = worst.max(s);
        bands.push((path, band));
        seen.push(format!("{path} {s:.3}"));
    }
    let empty = super::stable_empty::empty_lists_fit(a).await?;
    let gallery = gallery_shift(a).await?;
    worst = worst.max(gallery);
    seen.push(format!("/admin/components {gallery:.3}"));
    if worst > LIMIT {
        return Err(format!("layout shift above {LIMIT}: {}", seen.join(", ")));
    }
    if let Some((path, band)) = bands.iter().find(|(_, b)| !(0..=1).contains(b)) {
        return Err(format!(
            "{path}: the card does not end after its rows ({band}px blank under the last row; -1: no rows and no empty message); all: {bands:?}"
        ));
    }
    Ok(format!(
        "layout shift of {} pages (lists and the gallery) at most {worst:.3} (limit {LIMIT}): {}; every list card ends right after its rows (blank band 0-1px); empty lists that do not scroll sideways at 768 px: {}",
        LISTS.len() + 1,
        seen.join(", "),
        empty.join(", ")
    ))
}

/// Can the checkbox be seen and clicked: inside the card, and the first thing at its middle?
fn checkbox_state(selector: &str) -> String {
    format!(
        "(() => {{ const c = document.querySelector({selector:?}); const card = document.querySelector('[data-testid=table-card]'); \
         if (!c) return 'missing'; const r = c.getBoundingClientRect(), k = card.getBoundingClientRect(); \
         if (r.left < k.left || r.right > k.right || r.top < k.top || r.bottom > k.bottom) return 'outside the card'; \
         if (r.width < 24 || r.height < 24) return 'smaller than 24px: ' + Math.round(r.width) + 'x' + Math.round(r.height); \
         const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); \
         return top && c.contains(top) ? 'ok' : 'covered by ' + (top ? top.className : 'nothing'); }})()"
    )
}

/// The card, its scrolling box and the width of every header cell, with the grid the header was given (why a list is too wide).
const GRID_DIAG: &str = "(() => { const s = document.querySelector('[data-testid=table-card] .dt-scroll'); if (!s) return 'no scroll box'; \
    const cells = [...document.querySelectorAll('.dt-head-row .dt-cell')].map(c => (c.dataset.testid || c.className) + ' ' + Math.round(c.getBoundingClientRect().width)); \
    const head = document.querySelector('.dt-head-row'); \
    const fixed = [...document.querySelectorAll('.dt-head-row > .dt-select, .dt-head-row > .dt-preview-head')].reduce((n, el) => n + el.getBoundingClientRect().width, 0); \
    const saved = Object.keys(localStorage).filter(k => k.includes('articles')).map(k => k + '=' + localStorage.getItem(k)).join(' | '); \
    return 'card ' + s.clientWidth + 'px, rows ' + s.scrollWidth + 'px, room ' + (s.clientWidth - fixed) + 'px; header ' + cells.join(', ') + '; grid ' + (head ? head.style.gridTemplateColumns : '') + '; saved ' + saved; })()";

const SCROLL_RIGHT: &str = "(() => { const s = document.querySelector('[data-testid=table-card] .dt-scroll'); s.scrollLeft = s.scrollWidth; return Math.round(s.scrollWidth - s.clientWidth); })()";

/// A window just wider than a phone (the phone layout starts at 900 px and shows two columns that fit the card): the list there has every
/// column and is wider than its card, which is what the frozen checkbox column is for.
const WIDE: (u32, u32) = (920, 700);

/// On a phone the list shows the title and the status and fits its card, with its checkbox inside the card and a target to click (issue 258).
async fn phone_list(a: &Admin) -> Result<String, String> {
    a.resize(800, 700).await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    a.settled().await?;
    let over: i64 = a.eval(SCROLL_RIGHT).await?;
    if over > 2 {
        let grid: String = a.eval(GRID_DIAG).await?;
        return Err(format!(
            "on a phone the list is {over}px wider than its card (two columns and the checkbox should fit); {grid}"
        ));
    }
    let state: String = a
        .eval(&checkbox_state(
            "[data-testid=item-row] [data-testid=select-row]",
        ))
        .await?;
    if state != "ok" {
        return Err(format!("on a phone, a row checkbox: {state}"));
    }
    Ok("on a phone the list fits its card without a sideways scroll, and its row checkbox is inside the card, 24px or more and clickable".into())
}

async fn sticky(a: &Admin) -> Result<String, String> {
    let phone = phone_list(a).await?;
    a.resize(WIDE.0, WIDE.1).await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    let wide: i64 = a.eval(SCROLL_RIGHT).await?;
    if wide < 100 {
        return Err(format!(
            "the list is not wider than its card ({wide}px) in a {} px window: nothing to scroll",
            WIDE.0
        ));
    }
    a.settled().await?;
    let mut parts = vec![];
    for (name, selector) in [
        ("the header checkbox", "[data-testid=select-all]"),
        (
            "a row checkbox",
            "[data-testid=item-row] [data-testid=select-row]",
        ),
    ] {
        let state: String = a.eval(&checkbox_state(selector)).await?;
        if state != "ok" {
            return Err(format!("scrolled {wide}px right, {name}: {state}"));
        }
        parts.push(name);
    }
    a.click("[data-testid=item-row] [data-testid=select-row]")
        .await?;
    a.wait_until(
        "the row to be selected",
        "document.querySelector('[data-testid=item-row] [data-testid=select-row]').getAttribute('aria-checked') === 'true'",
    )
    .await?;
    a.click("[data-testid=bulk-clear]").await?;
    let opaque: bool = a
        .eval("(() => { const c = getComputedStyle(document.querySelector('[data-testid=item-row] .dt-select')).backgroundColor; return !/rgba\\(.*, 0\\)|transparent/.test(c); })()")
        .await?;
    if !opaque {
        return Err(
            "the checkbox column has a see-through background: rows would show through it".into(),
        );
    }
    Ok(format!(
        "list scrolled {wide}px to the right in a {} px window: {} inside the card, 24px or more, visible and clickable (a click selects the row); the column is opaque; {phone}",
        WIDE.0,
        parts.join(" and ")
    ))
}

pub(crate) async fn stable(base: &str, r: &mut Report) {
    let a = match Admin::open_sized(base, 1440, 900, false).await {
        Ok(a) => a,
        Err(e) => {
            r.record("shift", false, e.clone());
            r.record("sticky", false, e);
            return;
        }
    };
    let signed = async {
        a.page
            .evaluate_on_new_document(OBSERVE)
            .await
            .map_err(|e| e.to_string())?;
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo())
            .await
    }
    .await;
    if let Err(e) = signed {
        let why = format!("could not sign in: {e}");
        r.record("shift", false, why.clone());
        r.record("sticky", false, why);
        a.close().await;
        return;
    }
    super::popover::popover(&a, r).await;
    // One after the other, each recorded as it ends, so each has its own time.
    for step in ["shift", "sticky"] {
        let result = if step == "shift" {
            shift(&a).await
        } else {
            sticky(&a).await
        };
        match result {
            Ok(d) => r.record(step, true, d),
            Err(e) => r.record(step, false, e),
        }
    }
    a.close().await;
}
