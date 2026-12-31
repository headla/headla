//! Clean URLs, refresh and direct links, back and forward, back link and
//! breadcrumbs, and the collection table filling the content area.

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("routes", 70)];

const TABLE_LAYOUT: &str = "(() => { const card = document.querySelector('[data-testid=table-card]').getBoundingClientRect(); \
    const main = document.querySelector('main'); \
    const mr = main.getBoundingClientRect().right - parseFloat(getComputedStyle(main).paddingRight); \
    const th = getComputedStyle(document.querySelector('[data-testid=items-table] .dt-head')).position; \
    const wrap = getComputedStyle(document.querySelector('[data-testid=table-card] .dt-scroll')).overflowY; \
    const bar = document.querySelector('[data-testid=table-card] .dt-footer').getBoundingClientRect(); \
    const titled = document.querySelectorAll('[data-testid=item-row] .dt-cell[id]').length; \
    return [Math.round(mr - card.right), Math.round(innerHeight - card.bottom), th, wrap, Math.round(card.bottom - bar.bottom), titled].join('|'); })()";

/// Navbar links, history back/forward.
async fn history(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=nav-authors]").await?;
    a.wait_until("authors", "location.pathname === '/admin/content/authors' && document.querySelectorAll('[data-testid=item-row]').length === 3").await?;
    a.click("[data-testid=nav-articles]").await?;
    a.wait_until("articles", "location.pathname === '/admin/content/articles' && document.querySelectorAll('[data-testid=item-row]').length >= 6").await?;
    a.eval::<bool>("(history.back(), true)").await?;
    a.wait_until("back to authors", "location.pathname === '/admin/content/authors' && document.querySelector('[data-testid=page-title]')?.innerText === 'Authors'").await?;
    a.eval::<bool>("(history.forward(), true)").await?;
    a.wait_until("forward to articles", "location.pathname === '/admin/content/articles' && document.querySelector('[data-testid=page-title]')?.innerText === 'Articles'").await
}

/// Direct link to an item, the breadcrumb back (the item and collection pages have no back link), refresh. Returns (back text, crumbs).
async fn links(a: &Admin) -> Result<(String, usize), String> {
    a.goto("/admin/content/authors/1").await?;
    a.wait_until(
        "item page from a direct link",
        "document.querySelector('[data-testid=field-name]')?.value === 'Mara Lindqvist'",
    )
    .await?;
    // The item page has no "Back to" link since its header is one row (issue 276): the breadcrumb is the way back.
    if a.count("[data-testid=back-link]").await != 0 {
        return Err("the item page still has a back link".into());
    }
    let crumb = a
        .count("[data-testid=breadcrumbs] a[href='/admin/content/authors']")
        .await;
    a.click("[data-testid=breadcrumbs] a").await?;
    a.wait_until("the breadcrumb back to the table", "location.pathname === '/admin/content/authors' && document.querySelectorAll('[data-testid=item-row]').length === 3").await?;
    a.eval::<bool>("(history.back(), true)").await?;
    a.wait_until("history back to the item", "location.pathname === '/admin/content/authors/1' && !!document.querySelector('[data-testid=field-name]')").await?;
    a.click("[data-testid=breadcrumbs] a").await?;
    a.wait_until(
        "breadcrumb link",
        "location.pathname === '/admin/content/authors'",
    )
    .await?;
    a.reload().await?;
    a.wait_until("same page after refresh", "location.pathname === '/admin/content/authors' && document.querySelectorAll('[data-testid=item-row]').length === 3").await?;
    a.goto("/admin/roles/018f0000-0000-7000-8000-00000000000b").await?;
    a.wait_until("the page of the Author role", "!!document.querySelector('[data-testid=role-page]') && document.querySelector('[data-testid=page-title]')?.innerText.trim() === 'Author'").await?;
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=fields-table]").await?;
    // The collection page has its breadcrumb and no second "Back to" link (issue #341); the breadcrumb names the collection, not its key.
    if a.count("[data-testid=back-link]").await != 0 {
        return Err("the collection page still has a back link beside its breadcrumb".into());
    }
    let here = a.text("[data-testid=breadcrumbs]").await?;
    if !here.contains("Articles") || here.contains("articles") {
        return Err(format!("the breadcrumb of the collection says \"{here}\""));
    }
    let back_text = a.text("[data-testid=breadcrumbs] a").await?;
    a.click("[data-testid=breadcrumbs] a").await?;
    a.wait_until("back to data model", "location.pathname === '/admin/model' && !!document.querySelector('[data-testid=collections-table]')").await?;
    Ok((back_text, crumb))
}

/// Full-size table: sticky header, own scrolling, pagination at the bottom.
async fn table(a: &Admin) -> Result<(i64, i64), String> {
    a.click("[data-testid=nav-articles]").await?;
    a.wait("[data-testid=item-row]").await?;
    let layout: String = a.eval(TABLE_LAYOUT).await?;
    let parts: Vec<&str> = layout.split('|').collect();
    let num = |i: usize| crate::driver::parts::number_at(&parts, i, 999);
    let fills = (0..=2).contains(&num(0)) && num(4).abs() <= 2;
    if parts.get(2) != Some(&"sticky") || parts.get(3) != Some(&"auto") || !fills || num(5) == 0 {
        return Err(format!("table layout: right gap {}, bottom gap {}, header {:?}, scroll {:?}, pagination gap {}, cells that can show a tooltip {}", num(0), num(1), parts.get(2), parts.get(3), num(4), num(5)));
    }
    Ok((num(0), num(5)))
}

pub(crate) async fn routes(a: &Admin, r: &mut Report) {
    let checked: Result<String, String> = async {
        history(a).await?;
        let (back_text, crumb) = links(a).await?;
        let (right, titled) = table(a).await?;
        Ok(format!(
            "clean paths (/admin/content/authors …), back/forward, direct links and refresh served by axum, the \"{back_text}\" breadcrumb of a collection and breadcrumb link ({crumb}); table reaches the right edge ({right}px gap), sticky header, scrolls inside, pagination pinned, {titled} cells able to show a tooltip"
        ))
    }
    .await;
    match checked {
        Ok(d) => r.record("routes", true, d),
        Err(e) => r.record("routes", false, format!("{e} (at {})", a.path().await)),
    }
}
