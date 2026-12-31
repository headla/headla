//! A pinned column keeps the width it has when it is pinned (issue #1213): on a list of two pages, whose second page has much longer
//! titles, Title and the pinned column after it stand where they stood on the first page. Part of the `table` step
//! (`pinning_and_hiding` in `datatable.rs`, whose demo list has one page only; that file has no room for the rows and the reads of this).

use super::datatable::{close_menu, open_menu};
use super::table_pin_later::measured_later;
use crate::driver::Admin;
use crate::target::Target;

/// The first page: ten short titles in the order of the title. The second page has the four long ones.
const FIRST: &str = "/admin/content/articles?size=10&search=Pin%20width&sort=title";

/// The list as the steps after this one expect it: every article, the usual page size.
const PLAIN: &str = "/admin/content/articles?size=25";

/// The width of the Title header, and how far the Slug header starts from the start of the row.
const PLACES: &str = "(() => { const box = k => document.querySelector(`[data-testid=th-${k}]`).getBoundingClientRect(); \
    return [box('title').width, box('slug').left - document.querySelector('.dt-head-row').getBoundingClientRect().left]; })()";

/// The values of the first phone card whose line starts elsewhere than Title's, or that draw the edge of a pinned column: in a card the
/// columns stand under each other, so a pin moves nothing there. Empty when all is well.
const CARD_FAULTS: &str = "(() => { const cells = [...document.querySelectorAll('[data-testid=item-row]')][0].querySelectorAll(':scope > .dt-cell[data-label]'); \
    if (cells.length < 2) return 'no lines in the card'; const start = cells[0].getBoundingClientRect().left; \
    return [...cells].filter(c => Math.abs(c.getBoundingClientRect().left - start) > 1 || getComputedStyle(c).boxShadow !== 'none') \
    .map(c => `${c.dataset.label} starts ${Math.round(c.getBoundingClientRect().left - start)}px in, shadow ${getComputedStyle(c).boxShadow}`).join('; '); })()";

/// The phone cards whose link reaches out of its own first cell: such a link opens another card's item. Empty when all is well.
const LINK_FAULTS: &str = "(() => { const links = [...document.querySelectorAll('[data-testid=item-row] .dt-row-link')]; if (!links.length) return 'no card has a link'; \
    return links.map((l, i) => { const a = l.getBoundingClientRect(), c = l.closest('.dt-cell').getBoundingClientRect(); \
      return a.left < c.left - 1 || a.top < c.top - 1 || a.right > c.right + 1 || a.bottom > c.bottom + 1 \
        ? `the link of card ${i + 1} is ${Math.round(a.width)} x ${Math.round(a.height)}px, its cell ${Math.round(c.width)} x ${Math.round(c.height)}px` : ''; }) \
    .filter(Boolean).join('; '); })()";

/// The width of the column of checkboxes before the first pinned column.
const SELECT: f64 = 44.0;

/// Ten articles with a short title and four with a long one, which sort after them.
fn rows() -> impl Iterator<Item = (String, String)> {
    (1..=14).map(|n| {
        let long = if n > 10 { " has a title that is much longer than every title on the page before it" } else { "" };
        (format!("Pin width {n:02}{long}"), format!("pin-width-{n:02}"))
    })
}

/// Wait until the list shows `count` rows, then read [`PLACES`] once nothing moves any more.
async fn places(a: &Admin, count: usize) -> Result<(f64, f64), String> {
    a.wait_until(&format!("{count} rows"), &format!("document.querySelectorAll('[data-testid=item-row]').length === {count}")).await?;
    a.settled().await?;
    a.eval(PLACES).await
}

/// Pin the column `key` in the open Columns menu.
async fn pin(a: &Admin, key: &str) -> Result<(), String> {
    a.click(&format!("[data-testid=col-pin-{key}]")).await?;
    let pinned = format!("document.querySelector('[data-testid=th-{key}]')?.classList.contains('pinned') === true");
    a.wait_until(&format!("{key} pinned"), &pinned).await
}

/// Is Title still `width` wide, and does Slug start right after it?
fn stands(when: &str, width: f64, (title, slug): (f64, f64)) -> Result<(), String> {
    if (title - width).abs() > 0.5 || (slug - SELECT - width).abs() > 0.5 {
        return Err(format!("{when}, Title is {title:.1}px wide and Slug starts at {slug:.1}px, not {width:.1}px and {:.1}px", SELECT + width));
    }
    Ok(())
}

async fn pin_and_turn(a: &Admin) -> Result<String, String> {
    a.goto(FIRST).await?;
    let (width, _) = places(a, 10).await?;
    open_menu(a).await?;
    pin(a, "title").await?;
    pin(a, "slug").await?;
    close_menu(a).await?;
    stands("once pinned", width, places(a, 10).await?)?;
    a.eval::<bool>("([...document.querySelectorAll('[data-testid=pagination] .page-btn')].find(b => b.innerText === '2').click(), true)").await?;
    // Before issue #1213 the pin took Title from 218 px to 200 px, and the long titles of this page then made it 548 px.
    stands("on the next page", width, places(a, 4).await?)?;
    std::fs::create_dir_all("shots/review-1213").map_err(|e| e.to_string())?;
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.settled().await?;
        a.screenshot(std::path::Path::new(&format!("shots/review-1213/pinned-page-2-{w}.png"))).await?;
    }
    for faults in [CARD_FAULTS, LINK_FAULTS] {
        let card: String = a.eval(faults).await?;
        if !card.is_empty() {
            return Err(format!("pinned columns in a phone card: {card}"));
        }
    }
    Ok(format!("a pinned Title stayed {width:.0}px wide on a page of longer titles, with Slug pinned right after it, and in a phone card both stand in line with the others and each card's link stays over its own title"))
}

/// The list with its first columns again, in the usual window.
async fn first_layout(a: &Admin) -> Result<(), String> {
    a.resize(1280, 800).await?;
    a.goto(PLAIN).await?;
    a.wait("[data-testid=item-row]").await?;
    open_menu(a).await?;
    a.click("[data-testid=columns-reset]").await?;
    close_menu(a).await
}

/// Pin Title and Slug, turn the page, pin columns that have no width yet, and leave the list with its first columns.
pub(super) async fn pinned_width_stays(a: &Admin, t: &Target) -> Result<String, String> {
    let turned = t.on_articles(rows(), async |_| pin_and_turn(a).await).await;
    let later = match &turned {
        Ok(_) => measured_later(a, t).await,
        Err(_) => Ok(String::new()),
    };
    let left = first_layout(a).await;
    // The fault of a check comes first: a clean-up that fails too must not hide it.
    let (turned, later) = (turned?, later?);
    left.map(|()| format!("{turned}; {later}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test, `ordered_means_every_neighbour_is_in_order` in `datatable.rs`, checks a reader of another part of the step.
    #[test]
    fn a_column_that_moved_by_more_than_half_a_pixel_is_a_fault() {
        assert!(stands("x", 213.0, (213.5, 256.5)).is_ok());
        assert!(stands("x", 213.0, (214.0, 257.0)).is_err(), "Title grew");
        assert!(stands("x", 213.0, (213.0, 258.0)).is_err(), "Slug moved");
    }
}
