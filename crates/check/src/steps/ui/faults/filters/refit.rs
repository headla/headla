//! The card's floor follows what is in it (issue #1416, follow-ups of #1302): a toolbar that changes height, a refit that must not move the
//! scrolled page, and a list with no rows that keeps its message in view. The closest check is `room` in the parent folder: it sets up the same
//! low window and largest text and measures the card with a footer; these reuse its page and put the toolbar and the scroll position to the test.

use super::{show, TIGHT_LARGE};
use crate::driver::Admin;

/// The card clips nothing (its content is not taller than the card).
pub(super) const FITS: &str = "(() => { const c = document.querySelector('[data-testid=table-card]'); return c.scrollHeight <= c.clientHeight + 1; })()";

/// The empty band at the bottom of the card: the card's height less the heights of its parts (a stale floor leaves one).
pub(super) const SLACK: &str = "(() => { const c = document.querySelector('[data-testid=table-card]'); \
    const parts = [...c.children].filter((e) => getComputedStyle(e).position !== 'absolute' && getComputedStyle(e).position !== 'fixed').reduce((n, e) => n + e.getBoundingClientRect().height, 0); \
    return Math.round(c.getBoundingClientRect().height - parts); })()";

/// The toolbar is made 120 px higher, the way a bulk bar or wrapped filters change it, and then as it was. The card must follow both ways.
pub(super) async fn toolbar_changes(a: &Admin) -> Result<Vec<String>, String> {
    show(a, TIGHT_LARGE).await?;
    let mut found = vec![];
    a.eval::<bool>("(() => { const t = document.querySelector('[data-testid=table-card] .dt-toolbar'); t.style.minHeight = (t.getBoundingClientRect().height + 120) + 'px'; return true; })()").await?;
    if a.wait_until("the card to hold its taller toolbar", FITS).await.is_err() {
        found.push("a taller toolbar is clipped: the floor of the card did not follow it".to_string());
    }
    a.eval::<bool>("(() => { document.querySelector('[data-testid=table-card] .dt-toolbar').style.minHeight = ''; return true; })()").await?;
    if a.wait_until("the card to follow its lower toolbar", &format!("{SLACK} <= 3")).await.is_err() {
        let band: i32 = a.eval(SLACK).await?;
        found.push(format!("a lower toolbar leaves a band of {band} px in the card: its floor is stale"));
    }
    Ok(found.into_iter().map(|f| format!("{}: {f}", super::PATH)).collect())
}

/// The page is scrolled to its end and the list is fitted again (a resize event): the page stays where it was.
pub(super) async fn page_stays(a: &Admin) -> Result<Vec<String>, String> {
    show(a, TIGHT_LARGE).await?;
    let before: i32 = a.eval("(() => { const m = document.querySelector('.main'); m.scrollTop = m.scrollHeight; return Math.round(m.scrollTop); })()").await?;
    if before < 1 {
        return Ok(vec![format!("{}: the page does not scroll in the largest text, so a refit was not measured", super::PATH)]);
    }
    a.eval::<bool>("(window.dispatchEvent(new Event('resize')), true)").await?;
    a.settled().await?;
    let after: i32 = a.eval("Math.round(document.querySelector('.main').scrollTop)").await?;
    Ok((after + 1 < before).then(|| format!("{}: a refit moved the scrolled page from {before} px to {after} px", super::PATH)).into_iter().collect())
}

/// The numbers of the loading list: the scroll box's own floor, its height, the heading and the first three loading bars, and the card's height.
const LOADING: &str = "(() => { const c = document.querySelector('[data-testid=table-card]'), s = c && c.querySelector('.dt-scroll'); if (!s) return null; \
    const high = (e) => e.getBoundingClientRect().height, bars = [...s.querySelectorAll('.dt-skeleton-row')].slice(0, 3); \
    return { floor: s.style.minHeight, card: c.style.minHeight, box: s.clientHeight, need: Math.round(high(s.querySelector('.dt-head')) + bars.reduce((n, r) => n + high(r), 0)), \
      bars: bars.length, height: Math.round(high(c)), top: Math.round(document.querySelector('.main').scrollTop) }; })()";

/// The list is held back while it loads, in the low window with the largest text (issue #1416): the heading and three loading bars have room, the
/// scroll box has its floor, and when the rows arrive the card does not jump and the scrolled page stays. The closest check is [`page_stays`], which
/// refits a list that is already drawn; this one holds the answer of the list back, so the watch is made again when the rows come. The list is
/// opened from another page of the admin, because a page load waits for its requests and would never end while they are held.
pub(super) async fn loading_floor(a: &Admin) -> Result<Vec<String>, String> {
    show(a, TIGHT_LARGE).await?;
    a.click("[data-testid=nav-users]").await?;
    a.wait("[data-testid=user-row]").await?;
    a.settled().await?;
    let mut held = a.hold("/activity?*").await?;
    let measured = measure_loading(a, &mut held).await;
    a.let_go(held).await;
    let (mut found, before, card) = measured?;
    a.wait_until("the rows to arrive", "!document.querySelector('[data-testid=table-loading]') && document.querySelector('[data-testid=activity-row]')").await?;
    a.settled().await?;
    let place = format!("{} while it loads in the largest text", super::PATH);
    let after: i32 = a.eval("Math.round(document.querySelector('.main').scrollTop)").await?;
    if after + 1 < before {
        found.push(format!("{place}: the rows came and moved the scrolled page from {before} px to {after} px"));
    }
    let now: i64 = a.eval("Math.round(document.querySelector('[data-testid=table-card]').getBoundingClientRect().height)").await?;
    // Rows may be taller or more than the bars, so the card may grow (the demo grows the list in a full run); it must not fall below what it was.
    if now + 12 < card {
        found.push(format!("{place}: the card shrank from {card} px to {now} px when the rows arrived"));
    }
    Ok(found)
}

/// The loading list while its request is held: its faults, where the page was scrolled to, and the card's height.
async fn measure_loading(a: &Admin, held: &mut crate::driver::Holding) -> Result<(Vec<String>, i32, i64), String> {
    a.click("[data-testid=nav-activity]").await?;
    a.wait("[data-testid=table-loading]").await?;
    if !a.one_held(held).await {
        return Err(format!("{}: the request of the list was not held, so the loading list was not measured", super::PATH));
    }
    a.frames(5).await?;
    let place = format!("{} while it loads in the largest text", super::PATH);
    let mut found = vec![];
    let early: serde_json::Value = a.eval(LOADING).await?;
    let (floor, boxed, need) = (early["floor"].as_str().unwrap_or(""), early["box"].as_i64().unwrap_or(0), early["need"].as_i64().unwrap_or(0));
    if early["bars"].as_i64().unwrap_or(0) < 3 {
        found.push(format!("{place}: fewer than three loading bars, so no room was measured"));
    }
    if floor.is_empty() {
        found.push(format!("{place}: the scroll box of the loading list has no floor"));
    }
    if boxed + 1 < need {
        found.push(format!("{place}: the loading list is {boxed} px high, its heading and three bars need {need} px"));
    }
    // The page is scrolled as far as it goes while the bars show.
    let top: i32 = a.eval("(() => { const m = document.querySelector('.main'); m.scrollTop = m.scrollHeight; return Math.round(m.scrollTop); })()").await?;
    if top < 1 {
        return Err(format!("{}: the page did not scroll while the list loaded, so a refit was not measured", super::PATH));
    }
    Ok((found, top, early["height"].as_i64().unwrap_or(0)))
}
