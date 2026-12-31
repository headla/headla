//! The Access table at both sizes (issue #106): on a desktop five columns whose collection names are never cut off with an ellipsis;
//! below 760 px one card for each collection with See, Add, Edit and Delete in a 2x2 grid, each labelled, nothing scrolling sideways,
//! and the side panel over the whole screen.

use super::roles_keys::choose;
use crate::driver::Admin;

/// Does a collection name get cut off (an ellipsis, or text wider than its cell)?
const CUT_OFF: &str = "[...document.querySelectorAll('[data-testid=permissions-table] th.coll')].filter(th => getComputedStyle(th).textOverflow === 'ellipsis' || th.scrollWidth > th.clientWidth + 1).length";

/// What the first card looks like on a phone: the labels of its cells, the columns and rows they fall in, whether its row is a grid,
/// whether the heading row is gone and whether the page scrolls sideways.
const CARD: &str = "(() => { const tr = document.querySelector('[data-testid=grant-row-articles]'); \
  const cells = [...tr.querySelectorAll('td.cell')]; \
  const rects = cells.map(c => c.getBoundingClientRect()); \
  return { labels: cells.map(c => getComputedStyle(c, '::before').content.replace(/\"/g, '')), \
    lefts: new Set(rects.map(r => Math.round(r.left))).size, tops: new Set(rects.map(r => Math.round(r.top))).size, \
    grid: getComputedStyle(tr).display === 'grid', \
    head: getComputedStyle(document.querySelector('[data-testid=permissions-table] thead')).display, \
    sideways: document.documentElement.scrollWidth - innerWidth }; })()";

/// The desktop table, then the phone cards and the full-screen panel; the window is put back after.
pub(super) async fn cards(a: &Admin) -> Result<String, String> {
    let cut: usize = a.eval(CUT_OFF).await?;
    if cut != 0 {
        return Err(format!("{cut} collection names are cut off on a desktop"));
    }
    a.resize(390, 844).await?;
    let result = async {
        a.wait_until(
            "the cards",
            "getComputedStyle(document.querySelector('[data-testid=grant-row-articles]')).display === 'grid'",
        )
        .await?;
        let card: serde_json::Value = a.eval(CARD).await?;
        let ok = card["labels"] == serde_json::json!(["See", "Add", "Edit", "Delete"])
            && card["lefts"] == 2
            && card["tops"] == 2
            && card["grid"] == true
            && card["head"] == "none"
            && card["sideways"].as_i64().unwrap_or(1) <= 0;
        if !ok {
            return Err(format!("the phone card is {card}"));
        }
        choose(a, "articles-select", 2).await?;
        a.wait("[data-testid=access-panel]").await?;
        let wide: bool = a
            .eval("(() => { const m = document.querySelector('.modal.side').getBoundingClientRect(); return m.width >= innerWidth - 1 && m.height >= innerHeight - 1; })()")
            .await?;
        a.click("[data-testid=panel-cancel]").await?;
        if !wide {
            return Err("the side panel does not fill the phone screen".into());
        }
        Ok("a desktop shows no cut-off names; below 760 px each collection is a card with See, Add, Edit and Delete in a labelled 2x2 grid, nothing scrolls sideways and the panel fills the screen".to_string())
    }
    .await;
    a.resize(1280, 800).await?;
    result
}
