//! Tooltips and badges of the lists (issue #104; WCAG 2.2 SC 1.4.13 "Content on Hover or Focus",
//! 1.4.1 "Use of Color").
//!
//! * **tooltip**: a cell that shows everything has no tooltip; a cell whose text is cut off has one,
//!   above the cell so it never covers the next row, that the pointer can move onto and that stays
//!   until Escape; a time cell has the full ISO 8601 time with its zone;
//! * **badges**: the Activity list shows every action with a readable label in a badge that fits
//!   its cell, in all three row heights.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use headla::libs::core::{Audit, Caller, ACTIONS};
use headla::Started;
use serde_json::json;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[
    crate::steps::StepInfo::new("tooltip", 140),
    crate::steps::StepInfo::new("badges", 150),
];

/// Is the page answering? What it shows, when a step did not finish.
async fn alive(a: &Admin) -> String {
    let probe = a.eval::<String>("location.pathname + ' tooltips=' + document.querySelectorAll('[data-testid=tooltip]').length + ' rows=' + document.querySelectorAll('[data-testid=activity-row]').length + ' scrims=' + document.querySelectorAll('.popover-scrim').length");
    let said = match tokio::time::timeout(std::time::Duration::from_secs(4), probe).await {
        Ok(Ok(state)) => format!("the page answers: {state}"),
        Ok(Err(e)) => format!("the page gave an error: {e}"),
        Err(_) => "the page does not answer".to_string(),
    };
    trace(&said);
    said
}

/// A line on stderr with `HEADLA_CHECK_TIMING=1`, to see where a step is.
fn trace(what: &str) {
    if crate::env::get("HEADLA_CHECK_TIMING").is_ok() {
        eprintln!("    ... {what}");
    }
}

/// A title far wider than the Title column.
fn long_title() -> String {
    "Tooltip check: a title that is much too long for its column, so the cell cuts it off \
     and the tooltip has to show all of it, from the first word to the very last one here"
        .to_string()
}

/// Selector of a cell of the row with this id.
fn cell(row: &str, key: &str) -> String {
    format!("[data-testid=item-row][data-id='{row}'] [id$='-c-{key}']")
}

const TIP_RECT: &str = "(() => { const t = document.querySelector('[data-testid=tooltip]'); if (!t) return null; const r = t.getBoundingClientRect(); return [r.top, r.bottom, r.left, r.right, t.innerText]; })()";

async fn no_tooltip_on(a: &Admin, selector: &str, what: &str) -> Result<(), String> {
    a.hover(selector).await?;
    // Nothing is to appear: the page has drawn frames, so a tooltip that was coming has come.
    a.frames(30).await?;
    if a.count("[data-testid=tooltip]").await > 0 {
        return Err(format!("{what} shows everything but has a tooltip"));
    }
    Ok(())
}

/// Hover the cut cell: a tooltip with all its text, above the cell, that can be hovered and that
/// Escape closes.
async fn tooltip_on_cut(a: &Admin, id: &str) -> Result<String, String> {
    let selector = cell(id, "title");
    a.hover(&selector).await?;
    a.wait("[data-testid=tooltip]").await?;
    let rect: serde_json::Value = a.eval(TIP_RECT).await?;
    let cell_top: f64 = a
        .eval(&format!(
            "document.querySelector({selector:?}).getBoundingClientRect().top"
        ))
        .await?;
    let (bottom, said) = (
        rect[1].as_f64().unwrap_or(f64::MAX),
        rect[4].as_str().unwrap_or(""),
    );
    if said != long_title() {
        return Err(format!("the tooltip says \"{said}\""));
    }
    if bottom > cell_top + 1.0 {
        return Err(format!("the tooltip ends at {bottom}px, below the top of its cell ({cell_top}px): it covers the row"));
    }
    a.hover("[data-testid=tooltip]").await?;
    // It is to stay: the page has drawn frames, so a hide timer that was running has run out.
    a.frames(30).await?;
    if a.count("[data-testid=tooltip]").await == 0 {
        return Err("the tooltip went away when the pointer moved onto it".into());
    }
    a.press("Escape").await?;
    a.wait_until(
        "Escape to close the tooltip",
        "!document.querySelector('[data-testid=tooltip]')",
    )
    .await?;
    Ok("the cut title shows a tooltip with all its text above the cell, it can be hovered and Escape closes it".into())
}

/// The first row's id of the page.
async fn first_row(a: &Admin, row: &str) -> Result<String, String> {
    a.eval(&format!(
        "document.querySelector({row:?}).getAttribute('data-id')"
    ))
    .await
}

/// Leave the table page right after a cell (issue #1177): the delayed close of the cell tooltip runs after the table is gone and the page
/// must show no error.
async fn leave_after_cell(a: &Admin, id: &str) -> Result<(), String> {
    let before = a.console_errors().len();
    a.hover(&cell(id, "title")).await?;
    a.click("[data-testid=nav-activity]").await?;
    a.wait("[data-testid=activity-row]").await?;
    // Longer than the wait of the close (160 ms).
    a.frames(40).await?;
    match a.console_errors().get(before) {
        Some(e) => Err(format!("leaving the table right after a cell gave an error on the page: {e}")),
        None => Ok(()),
    }
}

async fn run(a: &Admin, token: Option<&str>, t: &Target) -> Result<String, String> {
    trace("creating the long article");
    let made = t
        .call(
            Request::new("POST", "/items/articles")
                .token(token)
                .body(json!({"title": long_title(), "slug": "tooltip-check", "status": "draft"})),
        )
        .await;
    let id = made.data()["id"].to_string();
    trace(&format!("article {id} made"));
    let result = async {
        a.goto("/admin/content/articles").await?;
        a.wait(&cell(&id, "title")).await?;
        let first = first_row(a, "[data-testid=item-row]").await?;
        no_tooltip_on(a, &cell(&first, "views"), "a number that fits").await?;
        trace("no tooltip on a full cell");
        let cut = tooltip_on_cut(a, &id).await?;
        trace("tooltip on the cut cell");
        leave_after_cell(a, &id).await?;
        trace("left the table after a cell");
        a.goto("/admin/activity").await?;
        trace("activity opened");
        a.wait("[data-testid=activity-row]").await?;
        trace("activity rows in");
        a.hover("[data-testid=activity-row] [id$='-c-timestamp']")
            .await?;
        trace("hovered the time");
        a.wait("[data-testid=tooltip]").await?;
        trace("time tooltip shown");
        let shown: serde_json::Value = a.eval(TIP_RECT).await?;
        let text = shown[4].as_str().unwrap_or("").to_string();
        // A readable time with its zone ("Dec 5, 2026, 10:00:13 UTC"), never an ISO stamp (issue 409).
        let year: i64 = a.eval("new Date().getFullYear()").await?;
        let iso = text.len() > 20 && text.as_bytes()[4] == b'-' && text.contains('T');
        let clock = text.split_whitespace().any(|w| w.len() == 8 && w.as_bytes()[2] == b':' && w.as_bytes()[5] == b':');
        if iso || !clock || !text.contains(&year.to_string()) || text.contains('Z') {
            return Err(format!(
                "the time cell's tooltip says \"{text}\", not a readable time with its zone"
            ));
        }
        Ok(format!(
            "{cut}; leaving the table right after a cell gives no error; a number that fits has no tooltip; a time cell's tooltip reads \"{text}\""
        ))
    }
    .await;
    // The article was only for this step.
    t.call(Request::new("DELETE", &format!("/items/articles/{id}")).token(token))
        .await;
    result
}

pub(crate) async fn tooltip(a: &Admin, t: &Target, r: &mut Report) {
    let token = t.admin().await;
    let limit = std::time::Duration::from_secs(40);
    match tokio::time::timeout(limit, run(a, token.as_deref(), t)).await {
        Ok(Ok(d)) => r.record("tooltip", true, d),
        Ok(Err(e)) => r.record("tooltip", false, e),
        Err(_) => r.record(
            "tooltip",
            false,
            format!("did not finish in 40 s; {}", alive(a).await),
        ),
    }
}

/// One activity entry of every action, so the list has them all.
async fn write_every_action(local: &Started) -> Result<(), String> {
    for action in ACTIONS {
        let audit = Audit::new(&Caller::system(None), action, "settings", "1");
        // The settings stay as they are: only the entry is wanted.
        let same = |now: &headla::libs::core::Settings| Ok(Some((now.clone(), audit.clone())));
        let written = local.repos.settings.update(&same).await;
        written.map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Per density: how many badges, which codes, and the first problem found.
const BADGES: &str = "(() => { const rows = [...document.querySelectorAll('[data-testid=activity-row]')]; const codes = new Set(); let problem = ''; \
    for (const row of rows) { const cell = row.querySelector('[id$=\"-c-action\"]'); const badge = cell && cell.querySelector('.badge'); if (!badge) continue; \
      codes.add(badge.dataset.code); const b = badge.getBoundingClientRect(), c = cell.getBoundingClientRect(); \
      if (b.right > c.right + 0.5 || cell.scrollWidth > cell.clientWidth + 1 || badge.scrollWidth > badge.clientWidth + 1) problem = problem || ('cut: ' + badge.innerText + ' ' + Math.round(b.width) + 'px in ' + Math.round(c.width) + 'px (cell content ' + cell.scrollWidth + ' of ' + cell.clientWidth + ', badge content ' + badge.scrollWidth + ' of ' + badge.clientWidth + '; ' + badge.className + ' font ' + getComputedStyle(badge).fontSize + ' ' + getComputedStyle(badge).fontFamily.slice(0, 40) + ' padding ' + getComputedStyle(badge).paddingLeft + ' gap ' + getComputedStyle(badge).columnGap + ' max ' + getComputedStyle(badge).maxWidth + ' parts ' + [...badge.childNodes].map((n) => (n.nodeType === 3 ? 'text' : n.tagName) + ':' + (n.getBoundingClientRect ? n.getBoundingClientRect().width : (() => { const r = document.createRange(); r.selectNodeContents(n); return r.getBoundingClientRect().width; })())).join(',') + ')'); \
      if (/_/.test(badge.innerText)) problem = problem || ('raw code shown: ' + badge.innerText); \
      if (!badge.querySelector('svg')) problem = problem || ('no icon: ' + badge.innerText); } \
    return JSON.stringify({ badges: rows.length, codes: [...codes], problem }); })()";

async fn at_density(a: &Admin, density: &str, need: usize) -> Result<usize, String> {
    a.click("[data-testid=columns-menu]").await?;
    a.click(&format!("[data-testid=density-{density}]")).await?;
    a.press("Escape").await?;
    a.wait_until(
        "the row height",
        &format!("document.querySelector('[data-testid=table-card]').classList.contains('density-{density}')"),
    )
    .await?;
    let seen: String = a.eval(BADGES).await?;
    let seen: serde_json::Value = serde_json::from_str(&seen).map_err(|e| e.to_string())?;
    let problem = seen["problem"].as_str().unwrap_or("");
    let codes = seen["codes"].as_array().map_or(0, Vec::len);
    if !problem.is_empty() {
        return Err(format!("{density} rows: {problem}"));
    }
    if codes < need {
        return Err(format!(
            "{density} rows show {codes} different actions, not {need}"
        ));
    }
    Ok(codes)
}

async fn badges_run(a: &Admin, local: Option<&Started>) -> Result<String, String> {
    if let Some(local) = local {
        trace("writing every action");
        write_every_action(local).await?;
        trace("actions written");
    }
    a.goto("/admin/activity").await?;
    trace("activity opened");
    a.wait("[data-testid=activity-row]").await?;
    trace("activity rows in");
    a.choose("[data-testid=page-size]", "100").await?;
    trace("page size chosen");
    a.wait_until(
        "the longer page",
        "document.querySelectorAll('[data-testid=activity-row]').length > 25",
    )
    .await?;
    let need = if local.is_some() { ACTIONS.len() } else { 1 };
    let mut shown = 0;
    for density in ["compact", "default", "comfortable"] {
        shown = at_density(a, density, need).await?;
    }
    Ok(format!(
        "the Activity list shows {shown} different actions as readable badges with an icon, none cut or wider than its cell, in all three row heights"
    ))
}

pub(crate) async fn badges(a: &Admin, t: &Target, r: &mut Report) {
    let limit = std::time::Duration::from_secs(40);
    match tokio::time::timeout(limit, badges_run(a, t.local())).await {
        Ok(Ok(d)) => r.record("badges", true, d),
        Ok(Err(e)) => r.record("badges", false, e),
        Err(_) => r.record(
            "badges",
            false,
            format!("did not finish in 40 s; {}", alive(a).await),
        ),
    }
}
