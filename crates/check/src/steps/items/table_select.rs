//! Selecting rows and the panel of a collection table (issue #257): a Shift-click selects a range; after a page is selected "Select all N" selects every
//! match and the delete question says how many items it is; nothing moves when the panel opens or rows are selected; the panel shows the values in the
//! format of their fields (a status as a badge, a date as the table writes it, not as ISO).

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};

crate::steps::auto_step!("table-select", 399, |c, r| {
    if let Some(admin) = c.admin {
        table_select(admin, c.target, r).await;
    }
});

const LIST: &str = "/admin/content/articles";
const ROWS: &str = "document.querySelectorAll('[data-testid=item-row]')";
const COUNT: &str = "(document.querySelector('[data-testid=bulk-count]')?.innerText ?? '')";
const PANEL: &str =
    "document.querySelector('[data-testid=app-shell]').classList.contains('aside-open')";
/// A click on a checkbox of a row, with Shift held.
const SHIFT_CLICK: &str = "(document.querySelectorAll('[data-testid=item-row] [data-testid=select-row]')[3].dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, shiftKey: true })), true)";

/// How many articles there are now, as the API counts them (the other steps have made some too).
async fn total(t: &Target, token: &str) -> usize {
    let r = t
        .call(Request::new("GET", "/items/articles?limit=1&count=matching").token(Some(token)))
        .await;
    r.body
        .as_ref()
        .and_then(|b| b["count"]["matching"].as_u64())
        .map_or(0, |n| n as usize)
}

/// The height of the bar above the rows and the top of the first row.
async fn places(a: &Admin) -> Result<(f64, f64), String> {
    let v: Vec<f64> = a
        .eval("[document.querySelector('.dt-toolbar').getBoundingClientRect().height, document.querySelector('[data-testid=item-row]').getBoundingClientRect().top]")
        .await?;
    Ok((v[0], v[1]))
}

/// Nothing moves when the panel opens or a row is selected.
async fn nothing_moves(a: &Admin) -> Result<String, String> {
    a.goto(LIST).await?;
    a.wait_until("rows", &format!("{ROWS}.length >= 6")).await?;
    let before = places(a).await?;
    a.click("[data-testid=toggle-aside]").await?;
    a.wait_until("the panel", PANEL).await?;
    a.frames(15).await?;
    let open = places(a).await?;
    a.click("[data-testid=item-row] [data-testid=select-row]")
        .await?;
    a.wait("[data-testid=bulk-bar]").await?;
    a.frames(15).await?;
    let selected = places(a).await?;
    for (what, now) in [("opening the panel", open), ("selecting a row", selected)] {
        if (now.0 - before.0).abs() > 0.5 || (now.1 - before.1).abs() > 0.5 {
            return Err(format!("{what} moved the bar from {:.1}px high and the rows from {:.1}px to {:.1}px high and {:.1}px", before.0, before.1, now.0, now.1));
        }
    }
    a.click("[data-testid=bulk-clear]").await?;
    Ok(format!("opening the panel and selecting a row moved nothing (the bar stays {:.0}px high, the first row {:.0}px down)", before.0, before.1))
}

/// A Shift-click ticks the rows from the last one ticked to this one.
async fn range(a: &Admin) -> Result<String, String> {
    a.goto(LIST).await?;
    a.wait_until("rows", &format!("{ROWS}.length >= 6")).await?;
    a.click("[data-testid=item-row] [data-testid=select-row]")
        .await?;
    a.eval::<bool>(SHIFT_CLICK).await?;
    a.wait_until("a range of four", &format!("{COUNT}.startsWith('4')"))
        .await?;
    Ok("a Shift-click on the fourth row after the first selected four rows".into())
}

/// "Select all N" after the page, and the question says how many it deletes (`n` is how many articles there are).
async fn everything(a: &Admin, n: usize) -> Result<String, String> {
    a.goto(&format!("{LIST}?size=10")).await?;
    a.wait_until("a page of ten", &format!("{ROWS}.length === 10"))
        .await?;
    a.click("[data-testid=select-all]").await?;
    a.wait_until(
        "the offer",
        "!!document.querySelector('[data-testid=bulk-select-all]')",
    )
    .await?;
    let offer = a.text("[data-testid=bulk-select-all]").await?;
    if !offer.contains(&n.to_string()) {
        return Err(format!("the offer says {offer:?}"));
    }
    a.click("[data-testid=bulk-select-all]").await?;
    a.wait_until("every article", &format!("{COUNT}.startsWith('{n}')"))
        .await?;
    a.click("[data-testid=bulk-delete]").await?;
    a.wait("[data-testid=confirm-modal]").await?;
    let asked = a.text("[data-testid=confirm-modal]").await?;
    a.eval::<bool>("(document.querySelector('[data-testid=confirm-modal] .modal-foot .btn-default').click(), true)").await?;
    if !asked.contains(&format!("Delete {n} articles?")) {
        return Err(format!("the question is {asked:?}"));
    }
    Ok(format!("after the page of ten, Select all {n} selected every article, and the question was \"Delete {n} articles?\""))
}

/// The panel shows a status as a badge and a date in the table's own words.
async fn panel_formats(a: &Admin) -> Result<String, String> {
    a.goto(LIST).await?;
    a.wait_until("rows", &format!("{ROWS}.length >= 6")).await?;
    if a.count("[data-testid=row-preview]").await > 0 {
        a.click("[data-testid=item-row] [data-testid=row-preview]")
            .await?;
    } else {
        a.click("[data-testid=item-row] .dt-cell:nth-child(3)")
            .await?;
    }
    a.wait("[data-testid=aside-selection]").await?;
    let (badges, text): (usize, String) = a
        .eval::<Vec<String>>("(() => { const p = document.querySelector('[data-testid=aside-selection]'); return [String(p.querySelectorAll('.badge').length), p.innerText]; })()")
        .await
        .map(|v| (v[0].parse().unwrap_or(0), v[1].clone()))?;
    let iso = text
        .split_whitespace()
        .any(|w| w.len() >= 16 && w.as_bytes().get(4) == Some(&b'-') && w.contains('T'));
    if badges == 0 || iso {
        return Err(format!(
            "the panel has {badges} badges and shows an ISO date: {text:?}"
        ));
    }
    Ok(format!(
        "the panel shows the status as a badge ({badges} badge(s)) and no ISO date"
    ))
}

/// Eight draft articles whose titles start "Select test".
fn rows() -> impl Iterator<Item = (String, String)> {
    (1..=8).map(|n| (format!("Select test {n}"), format!("select-test-{n}")))
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    t.on_articles(rows(), async |token| {
        let one = nothing_moves(a).await?;
        let two = range(a).await?;
        let three = everything(a, total(t, token).await).await?;
        let four = panel_formats(a).await?;
        Ok(format!("{one}; {two}; {three}; {four}"))
    })
    .await
}

pub(crate) async fn table_select(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("table-select", true, d),
        Err(e) => r.record(
            "table-select",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}
