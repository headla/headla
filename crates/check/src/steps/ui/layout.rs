//! The app layout: the left sidebar collapses to icons and back, the right
//! panel opens and closes (buttons and the `[` and `]` keys), the choice is
//! remembered after a refresh, and no list leaves empty space on its right.

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("layout", 90)];

const NAV_WIDTH: &str =
    "Math.round(document.querySelector('[data-testid=app-navbar]').getBoundingClientRect().width)";
const NAV_TIPS: &str = "document.querySelectorAll('.nav-link[title]').length";
const ASIDE_OPEN: &str = "(() => { const a = document.querySelector('[data-testid=app-aside]'); return !!a && !a.hidden && a.getBoundingClientRect().width > 100; })()";

/// How far the page (not a table) is wider than the window.
const PAGE_OVERFLOW: &str = "Math.max(document.documentElement.scrollWidth - innerWidth, document.querySelector('main').scrollWidth - document.querySelector('main').clientWidth)";

/// A key press on the page, as the keyboard would send it.
fn key(k: &str) -> String {
    format!("(document.body.dispatchEvent(new KeyboardEvent('keydown', {{ key: {k:?}, bubbles: true, cancelable: true }})), true)")
}

/// Space between the table card and the right edge of the page area.
const RIGHT_GAP: &str = "(() => { const c = document.querySelector('[data-testid=table-card]'); const m = document.querySelector('main'); \
    if (!c) return -1; return Math.round(m.getBoundingClientRect().right - parseFloat(getComputedStyle(m).paddingRight) - c.getBoundingClientRect().right); })()";

async fn nav_width(a: &Admin) -> Result<i64, String> {
    a.eval(NAV_WIDTH).await
}

async fn sidebar(a: &Admin) -> Result<String, String> {
    let wide = nav_width(a).await?;
    a.click("[data-testid=toggle-nav]").await?;
    a.wait_until("the sidebar to collapse", &format!("{NAV_WIDTH} < 100"))
        .await?;
    let narrow = nav_width(a).await?;
    let tips: i64 = a.eval(NAV_TIPS).await?;
    let labels: bool = a.eval("[...document.querySelectorAll('.nav-link .nav-label')].every(l => l.getBoundingClientRect().width <= 1)").await?;
    if tips < 5 || !labels {
        return Err(format!(
            "collapsed sidebar: {tips} links with tooltip labels, labels hidden {labels}"
        ));
    }
    a.click("[data-testid=toggle-nav]").await?;
    a.wait_until("the sidebar to expand", &format!("{NAV_WIDTH} > 200"))
        .await?;
    Ok(format!(
        "sidebar {wide}px → {narrow}px icons with {tips} tooltip labels → back"
    ))
}

async fn right_panel(a: &Admin) -> Result<String, String> {
    if a.eval::<bool>(ASIDE_OPEN).await? {
        return Err("the right panel should start closed".into());
    }
    // A click on a row opens the item (issue #252); the quick look is the preview button at the end of the row.
    a.click("[data-testid=item-row] [data-testid=row-preview]")
        .await?;
    a.wait_until("the preview button to open the panel", ASIDE_OPEN)
        .await?;
    a.wait_until(
        "the clicked row in the panel",
        "!!document.querySelector('[data-testid=aside-selection]') && (document.querySelector('[data-testid=aside-title]')?.innerText || '').length > 0",
    )
    .await?;
    a.click("[data-testid=toggle-aside]").await?;
    a.wait_until("the right panel to close", &format!("!{ASIDE_OPEN}"))
        .await?;
    a.click("[data-testid=toggle-aside]").await?;
    a.wait_until("the right panel to open", ASIDE_OPEN).await?;
    a.click("[data-testid=aside-close]").await?;
    a.wait_until("the panel's own close button", &format!("!{ASIDE_OPEN}"))
        .await?;
    a.click("[data-testid=toggle-aside]").await?;
    a.wait_until("the right panel to open again", ASIDE_OPEN)
        .await?;
    Ok("right panel starts closed, opens from the preview button of a row, and opens and closes from the page header and its own button".into())
}

async fn shortcuts(a: &Admin) -> Result<String, String> {
    a.eval::<bool>(&key("[")).await?;
    a.wait_until("[ to collapse", &format!("{NAV_WIDTH} < 100"))
        .await?;
    a.eval::<bool>(&key("[")).await?;
    a.wait_until("[ to expand", &format!("{NAV_WIDTH} > 200"))
        .await?;
    a.eval::<bool>(&key("]")).await?;
    a.wait_until("] to close", &format!("!{ASIDE_OPEN}"))
        .await?;
    a.eval::<bool>(&key("]")).await?;
    a.wait_until("] to open", ASIDE_OPEN).await?;
    // Typing a bracket in a field is just typing.
    a.type_into("[data-testid=search]", "[]").await?;
    // Nothing is to happen: the page has drawn frames, so a panel that was going to move has.
    a.frames(30).await?;
    if nav_width(a).await? < 200 || !a.eval::<bool>(ASIDE_OPEN).await? {
        return Err("typing [ ] in the search box moved a panel".into());
    }
    a.set_value("[data-testid=search]", "").await?;
    Ok("[ and ] collapse and expand the panels, and do nothing while typing in a field".into())
}

/// Collapse the sidebar, close the panel, refresh: both stay as left.
async fn remembered(a: &Admin) -> Result<String, String> {
    a.click("[data-testid=toggle-nav]").await?;
    a.click("[data-testid=toggle-aside]").await?;
    a.wait_until(
        "both panels to change",
        &format!("{NAV_WIDTH} < 100 && !{ASIDE_OPEN}"),
    )
    .await?;
    a.reload().await?;
    a.wait("[data-testid=app-navbar]").await?;
    a.wait_until(
        "the layout kept after a refresh",
        &format!("{NAV_WIDTH} < 100 && !{ASIDE_OPEN}"),
    )
    .await?;
    let gap_closed = lists_fill(a).await?;
    a.click("[data-testid=toggle-nav]").await?;
    a.click("[data-testid=toggle-aside]").await?;
    a.wait_until(
        "both panels back",
        &format!("{NAV_WIDTH} > 200 && {ASIDE_OPEN}"),
    )
    .await?;
    Ok(format!(
        "sidebar collapsed and panel closed stayed that way after a refresh ({gap_closed})"
    ))
}

/// Every list reaches the right edge of its area.
async fn lists_fill(a: &Admin) -> Result<String, String> {
    let mut gaps = vec![];
    for (nav, ready) in [
        ("nav-articles", "item-row"),
        ("nav-users", "user-row"),
        ("nav-activity", "activity-row"),
        ("nav-roles", "role-row-018f0000-0000-7000-8000-000000000001"),
    ] {
        crate::steps::ui::hub::go(a, nav).await?;
        a.wait(&format!("[data-testid={ready}]")).await?;
        let gap: i64 = a.eval(RIGHT_GAP).await?;
        if !(0..=2).contains(&gap) {
            return Err(format!(
                "{nav}: the table stops {gap}px short of the right edge"
            ));
        }
        let sideways: i64 = a.eval(PAGE_OVERFLOW).await?;
        if sideways > 1 {
            return Err(format!("{nav}: the page scrolls sideways by {sideways}px"));
        }
        gaps.push(format!("{nav} {gap}px"));
    }
    a.click("[data-testid=nav-articles]").await?;
    a.wait("[data-testid=item-row]").await?;
    Ok(format!(
        "right gaps: {}; no sideways page scroll",
        gaps.join(", ")
    ))
}

async fn run(a: &Admin) -> Result<String, String> {
    a.click("[data-testid=nav-articles]").await?;
    a.wait("[data-testid=item-row]").await?;
    let side = sidebar(a).await?;
    let panel = right_panel(a).await?;
    let keys = shortcuts(a).await?;
    let wide = lists_fill(a).await?;
    let kept = remembered(a).await?;
    Ok(format!("{side}; {panel}; {keys}; {wide}; {kept}"))
}

pub(crate) async fn layout(a: &Admin, r: &mut Report) {
    match run(a).await {
        Ok(d) => r.record("layout", true, d),
        Err(e) => r.record("layout", false, format!("{e} (at {})", a.path().await)),
    }
}
