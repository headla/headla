//! The collection table keeps the person's place (issue #257): page, size, search and sort are in the address, so Back from an item and a reload land
//! on page 2 with the same search; a relation column sorts by the name of the related item; the search box asks once after a pause in typing, not
//! for every key; the `/` key focuses the search box.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;

crate::steps::auto_step!("table-place", 399, |c, r| {
    if let Some(admin) = c.admin {
        table_place(admin, c.target, r).await;
    }
});

const LIST: &str = "/admin/content/articles";
const ROWS: &str = "document.querySelectorAll('[data-testid=item-row]')";
const TITLES: &str = "[...document.querySelectorAll('[data-testid=item-row]')].map(r => r.querySelector('[id$=\"-c-title\"]')?.innerText ?? '').join('|')";

/// The table has drawn rows and is not loading: how many rows a page shows depends on the size the table has, which this step does not own.
const LOADED: &str = "!document.querySelector('[data-testid=table-loading]') && document.querySelectorAll('[data-testid=item-row]').length > 0";

async fn search_of(a: &Admin) -> Result<String, String> {
    a.eval("location.search").await
}

/// Page 2 of a search, an item opened, Back: page 2 with the same search; and a reload.
async fn back_and_reload(a: &Admin) -> Result<String, String> {
    a.goto(&format!("{LIST}?size=10&search=Place%20test"))
        .await?;
    a.wait_until("ten rows of the search", &format!("{ROWS}.length === 10"))
        .await?;
    a.eval::<bool>("([...document.querySelectorAll('[data-testid=pagination] .page-btn')].find(b => b.innerText === '2').click(), true)")
        .await?;
    a.wait_until("page 2: four rows", &format!("{ROWS}.length === 4"))
        .await?;
    let on_two: String = a.eval(TITLES).await?;
    let at = search_of(a).await?;
    if !at.contains("page=2") || !at.contains("search=Place%20test") || !at.contains("size=10") {
        return Err(format!("the address after page 2 is {at:?}"));
    }
    // A click on a row makes it the active one, and Enter opens it (whether or not the click did already).
    a.click("[data-testid=item-row]").await?;
    a.press("Enter").await?;
    a.wait_until(
        "an item page",
        "/^\\/admin\\/content\\/articles\\/\\d+$/.test(location.pathname)",
    )
    .await?;
    a.eval::<bool>("(history.back(), true)").await?;
    a.wait_until(
        "the list again",
        &format!("location.pathname === {LIST:?} && {ROWS}.length === 4"),
    )
    .await?;
    let back: String = a.eval(TITLES).await?;
    let typed: String = a
        .eval("document.querySelector('[data-testid=search]').value")
        .await?;
    if back != on_two || typed != "Place test" || !search_of(a).await?.contains("page=2") {
        return Err(format!(
            "Back lands on {back:?} with the search {typed:?} at {}",
            search_of(a).await?
        ));
    }
    a.reload().await?;
    a.wait_until("page 2 after a reload", &format!("{ROWS}.length === 4"))
        .await?;
    let reloaded: String = a.eval(TITLES).await?;
    if reloaded != on_two {
        return Err(format!("a reload shows {reloaded:?}, not {on_two:?}"));
    }
    Ok("page 2 of a search, an item opened, Back lands on page 2 with the same search, and so does a reload (the address holds page, size and search)".into())
}

/// A click on the author column sorts by the author's name.
async fn relation_sort(a: &Admin) -> Result<String, String> {
    a.goto(LIST).await?;
    a.wait_until("the articles", LOADED).await?;
    a.click("[data-testid=sort-author]").await?;
    a.wait_until("the sort", "document.querySelector('[data-testid=th-author]').getAttribute('aria-sort') === 'ascending'").await?;
    a.wait_until("rows again", LOADED).await?;
    a.settled().await?;
    let names: Vec<String> = a
        .eval("[...document.querySelectorAll('[data-testid=item-row]')].map(r => (r.querySelector('[id$=\"-c-author\"]')?.innerText ?? '').trim())")
        .await?;
    // An article with no author has no name: those come first (nulls first), then the names in order.
    let (blank, named): (Vec<String>, Vec<String>) = names.iter().cloned().partition(|n| n.is_empty());
    let mut sorted = named.clone();
    sorted.sort_by_key(|n| n.to_lowercase());
    let expected: Vec<String> = blank.into_iter().chain(sorted).collect();
    if names != expected || names.iter().all(String::is_empty) {
        return Err(format!("sorted by author the names read {names:?}"));
    }
    Ok(format!(
        "sorting the author column puts the names in order: {}",
        names.join(", ")
    ))
}

/// Typing "release" asks the list once, after the pause, and "/" focuses the search box.
async fn typing_and_slash(a: &Admin) -> Result<String, String> {
    a.goto(LIST).await?;
    a.wait_until("the articles", LOADED).await?;
    a.eval::<bool>("(performance.clearResourceTimings(), true)")
        .await?;
    a.type_into("[data-testid=search]", "release").await?;
    a.wait_until("the one match", &format!("{ROWS}.length === 1"))
        .await?;
    let asked: usize = a
        .eval("performance.getEntriesByType('resource').filter(r => r.name.includes('/items/articles') && r.name.includes('search=')).length")
        .await?;
    if asked != 1 {
        return Err(format!(
            "typing a word of 7 letters asked the list {asked} times"
        ));
    }
    a.eval::<bool>("(document.activeElement.blur(), true)")
        .await?;
    let focused: bool = a
        .eval("(() => { const e = new KeyboardEvent('keydown', { key: '/', bubbles: true, cancelable: true }); document.body.dispatchEvent(e); return e.defaultPrevented && document.activeElement?.dataset.testid === 'search'; })()")
        .await?;
    if !focused {
        return Err("the / key did not focus the search box".into());
    }
    Ok("typing \"release\" asked the list once; the / key focuses the search box".into())
}

/// Fourteen articles whose titles start "Place test", so that a page of ten has a second page and a search finds exactly them.
fn rows() -> impl Iterator<Item = (String, String)> {
    (1..=14).map(|n| (format!("Place test {n:02}"), format!("place-test-{n:02}")))
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    t.on_articles(rows(), async |_| {
        let one = back_and_reload(a).await?;
        let two = relation_sort(a).await?;
        let three = typing_and_slash(a).await?;
        Ok(format!("{one}; {two}; {three}"))
    })
    .await
}

pub(crate) async fn table_place(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("table-place", true, d),
        Err(e) => r.record("table-place", false, format!("{e} (at {})", a.path().await)),
    }
}
