//! A column header dragged with the pointer moves its column (issue #490): the header is an item of the shared sortable list, so the
//! step drags `th-title` past `th-views` as a person does and reads back the order of the headers, then resets the columns.
//! Closest step: `table` in `datatable.rs` (pin, hide, reset); it does not drag a header, and its list is not in a state to be reordered.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;

crate::steps::auto_step!("header-order", 398, |c, r| {
    if let Some(admin) = c.admin {
        header_order(admin, c.target, r).await;
    }
});

const HEADS: &str = "[...document.querySelectorAll('.dt-head-row .dt-cell')].map(h => h.dataset.testid).filter(k => k && k.startsWith('th-')).join('|')";

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let rows = (1..=3).map(|n| (format!("Header order {n}"), format!("header-order-{n}")));
    t.on_articles(rows, async |_| {
        a.goto("/admin/content/articles").await?;
        a.wait("[data-testid=item-row]").await?;
        let before: String = a.eval(HEADS).await?;
        let at = |key: &str| before.split('|').position(|k| k == key);
        let (Some(title), Some(views)) = (at("th-title"), at("th-views")) else {
            return Err(format!("the headers are {before:?}"));
        };
        if title >= views {
            return Err(format!("Title is not left of Views to begin with: {before}"));
        }
        // Drag the Title header onto the right half of the Views header.
        a.drag_onto("[data-testid=th-title]", "[data-testid=th-views]", (0.85, 0.5)).await?;
        a.wait_until(
            "Title after Views",
            &format!("(() => {{ const k = {HEADS}.split('|'); return k.indexOf('th-title') > k.indexOf('th-views'); }})()"),
        )
        .await?;
        let after: String = a.eval(HEADS).await?;
        // The new order is kept after a refresh, and Reset columns gives the first one again.
        a.reload().await?;
        a.wait("[data-testid=item-row]").await?;
        let kept: String = a.eval(HEADS).await?;
        a.click("[data-testid=columns-menu]").await?;
        a.click("[data-testid=columns-reset]").await?;
        a.eval::<bool>("(document.querySelector('.popover-scrim')?.click(), true)").await?;
        a.wait_until("the first order", &format!("{HEADS} === {before:?}")).await?;
        if kept != after {
            return Err(format!("after a refresh the headers are {kept}, not {after}"));
        }
        Ok(format!("dragging Title past Views gave {after}; kept after a refresh; Reset columns gave {before}"))
    })
    .await
}

pub(crate) async fn header_order(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("header-order", true, d),
        Err(e) => r.record("header-order", false, format!("{e} (at {})", a.path().await)),
    }
}
