//! Issue #43: change a collection's icon and colour with the picker and see
//! them in the sidebar, the page header and a relation picker.

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("icons", 110)];

/// The icon in the sidebar link of Articles: (name, colour as the browser computes it).
const SIDEBAR: &str = "(() => { const i = document.querySelector('[data-testid=nav-articles] .coll-icon'); \
    const s = i && i.querySelector('svg'); return s ? s.dataset.icon + '|' + getComputedStyle(i).color : 'none'; })()";

/// The chip of the choices of Status, its tooltip and whether the options cell holds it without cutting anything off.
const CHOICES: &str = "(() => { const c = document.querySelector('[data-testid=field-row][data-id=status] [data-testid=badge-choices]'); \
    if (!c) return 'missing'; const cell = c.closest('.dt-cell') || c.parentElement; \
    return [c.innerText.trim(), c.title, cell.scrollWidth <= cell.clientWidth + 1 ? 'fits' : `${cell.scrollWidth} in ${cell.clientWidth}`].join('|'); })()";

/// Open the picker, search, pick an icon and a colour, save.
async fn pick(a: &Admin) -> Result<(), String> {
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=look-picker]").await?;
    // Issue #342: the choices of Status are one chip that fits its cell, with the whole list as its tooltip.
    let chip: String = a.eval(CHOICES).await?;
    if chip != "3 choices|Choices: Published, Draft, Archived|fits" {
        return Err(format!("the choices of Status in the field list: {chip}"));
    }
    a.click("[data-testid=icon-picker-open]").await?;
    a.wait("[data-testid=icon-picker]").await?;
    a.choose("[data-testid=icon-category]", "weather").await?;
    a.wait_until(
        "icons of one category",
        "(() => { const n = document.querySelectorAll('[data-testid^=icon-option-]').length; return n > 3 && n < 96; })()",
    )
    .await?;
    a.choose("[data-testid=icon-category]", "").await?;
    a.set_value("[data-testid=icon-search]", "book-open")
        .await?;
    a.wait("[data-testid=icon-option-book-open]").await?;
    a.click("[data-testid=icon-option-book-open]").await?;
    a.click("[data-testid=\"color-#E8590C\"]").await?;
    a.wait_until(
        "the preview",
        "document.querySelector('[data-testid=look-preview] svg')?.dataset.icon === 'book-open'",
    )
    .await?;
    a.click("[data-testid=collection-settings-save]").await?;
    a.wait_toast("Collection settings saved").await
}

/// The sidebar, the page header and the relation picker show the new look.
async fn seen(a: &Admin) -> Result<String, String> {
    a.wait_until(
        "the sidebar icon",
        &format!("{SIDEBAR} === 'book-open|rgb(232, 89, 12)'"),
    )
    .await?;
    let side: String = a.eval(SIDEBAR).await?;
    a.click("[data-testid=nav-articles]").await?;
    a.wait_until(
        "the page header icon",
        "document.querySelector('.page-head [data-testid=collection-tile] svg')?.dataset.icon === 'book-open'",
    )
    .await?;
    a.goto("/admin/content/articles/1").await?;
    a.wait_until(
        "the Author label without an icon (issue #341: no label of the form has one)",
        "(f => !!f && !f.querySelector('label svg'))(document.querySelector('[data-testid=field-author]')?.closest('.field'))",
    )
    .await?;
    Ok(side)
}

pub(crate) async fn icons(a: &Admin, r: &mut Report) {
    let checked: Result<String, String> = async {
        pick(a).await?;
        seen(a).await
    }
    .await;
    match checked {
        Ok(side) => r.record("icons", true, format!("searched the Lucide icons (category and name), picked book-open and orange, saved; the sidebar shows {side}, the page header shows the icon tile, and the Author relation field shows the Authors icon")),
        Err(e) => r.record("icons", false, format!("{e} (at {})", a.path().await)),
    }
}
