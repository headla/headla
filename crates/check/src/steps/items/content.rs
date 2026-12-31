//! The core loop, as a person would do it: move between collections (move),
//! create an item with the form (act), and what is on screen (hud).

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use headla::libs::db::query::tcol;
use sea_query::{Alias, Expr, ExprTrait, Query};
use serde_json::Value;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[
    crate::steps::StepInfo::new("move", 40),
    crate::steps::StepInfo::new("act", 50),
    crate::steps::StepInfo::new("hud", 60),
];

const CLEAR_SEARCH: &str = "(()=>{const i=document.querySelector('[data-testid=search]');const s=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set;s.call(i,'');i.dispatchEvent(new Event('input',{bubbles:true}));return true})()";

async fn moved(a: &Admin) -> Result<String, String> {
    a.wait("[data-testid=item-row]").await?;
    a.click("[data-testid=nav-authors]").await?;
    a.wait_until("the Authors table", "document.querySelector('[data-testid=page-title]')?.innerText === 'Authors' && document.querySelectorAll('[data-testid=item-row]').length === 3").await?;
    a.click("[data-testid=nav-articles]").await?;
    a.wait_until("the Articles table", "document.querySelector('[data-testid=page-title]')?.innerText === 'Articles' && document.querySelectorAll('[data-testid=item-row]').length === 6").await?;
    a.type_into("[data-testid=search]", "roadmap").await?;
    a.wait_until(
        "search results",
        "document.querySelectorAll('[data-testid=item-row]').length === 1",
    )
    .await?;
    let found = a.text("[data-testid=item-row]").await?;
    a.eval::<bool>(CLEAR_SEARCH).await?;
    a.wait_until(
        "all articles again",
        "document.querySelectorAll('[data-testid=item-row]').length === 6",
    )
    .await?;
    let path: String = a.eval("location.pathname").await?;
    let first: Vec<&str> = found.split_whitespace().take(4).collect();
    Ok(format!("clicked Authors (3 rows) then Articles (6 rows) in the navbar, now at {path}; searching \"roadmap\" left 1 row ({})", first.join(" ")))
}

/// The article created in the admin, read from PostgreSQL (in-process) or the API.
async fn stored_article(t: &Target) -> Result<(Value, Value, &'static str), String> {
    if let Some(local) = t.local() {
        let sel = Query::select()
            .expr(Expr::cust("to_jsonb(t0)"))
            .from_as(Alias::new("articles"), Alias::new("t0"))
            .and_where(tcol("t0", "slug").eq("self-test-article"))
            .to_owned();
        let rows = local.db.fetch_items(sel).await.map_err(|e| e.to_string())?;
        let row = rows.first().ok_or("the new article is not in PostgreSQL")?;
        return Ok((row["id"].clone(), row["status"].clone(), "PostgreSQL"));
    }
    let token = t.admin().await;
    let r = t
        .call(
            Request::new("GET", "/items/articles?filter[slug][_eq]=self-test-article")
                .token(token.as_deref()),
        )
        .await;
    let row = r
        .data()
        .get(0)
        .cloned()
        .ok_or("the new article is not in the API")?;
    Ok((row["id"].clone(), row["status"].clone(), "the API"))
}

async fn acted(a: &Admin, t: &Target) -> Result<String, String> {
    a.click("button[aria-label='New article']").await?;
    a.type_into("[data-testid=field-title]", "Self-test article")
        .await?;
    a.set_value("[data-testid=field-slug]", "self-test-article")
        .await?;
    a.click("[data-testid=save]").await?;
    a.wait_until(
        "the new item in the table",
        "document.querySelector('[data-testid=item-count]')?.innerText === '7 articles'",
    )
    .await?;
    let (id, status, source) = stored_article(t).await?;
    Ok(format!(
        "clicked New article, typed title and slug, clicked Save; {source} row id {id} status {status}; the table now says \"7 articles\" (one page: the count once)"
    ))
}

const HUD: [(&str, &str); 9] = [
    ("[data-testid=app-header]", "header bar"),
    ("[data-testid=app-navbar]", "navbar"),
    ("[data-testid=nav-articles]", "collection links"),
    ("[data-testid=page-title]", "page title"),
    ("[data-testid=search]", "search box"),
    ("[data-testid=filter-toggle]", "filter controls"),
    ("[data-testid=items-table]", "items table"),
    ("[data-testid=item-count]", "item count"),
    ("[data-testid=sign-out]", "sign-out button"),
];

async fn hud(a: &Admin, r: &mut Report) {
    let mut missing = vec![];
    for (sel, what) in HUD {
        if a.count(sel).await == 0 {
            missing.push(what);
        }
    }
    let (project, count) = match (a.text("[data-testid=project-name]").await, a.text("[data-testid=item-count]").await) {
        (Ok(project), Ok(count)) => (project, count),
        (Err(e), _) | (_, Err(e)) => return r.record("hud", false, format!("the header could not be read: {e}")),
    };
    if project.is_empty() {
        missing.push("project name");
    }
    if a.count("nav").await != 1 {
        missing.push("exactly one navbar");
    }
    // The six articles are one page: there is no pager (a pager is for more than one page).
    if a.count("[data-testid=pagination]").await != 0 {
        missing.push("no pager for a single page");
    }
    // Rows that fit on the smallest page have no page-size select either (issue #341).
    if a.count("[data-testid=page-size]").await != 0 {
        missing.push("no page-size select for rows that fit on one page");
    }
    // One page says its count once ("7 articles"), not a range of the rows it shows (issue #341).
    let once = count.strip_suffix(" articles").is_some_and(|n| n.parse::<u32>().is_ok());
    if !once {
        missing.push("the count of the articles said once");
    }
    if missing.is_empty() {
        r.record("hud", true, format!("header with project \"{project}\", one navbar with collection links, title, search, filters, table, \"{count}\" and the page size are shown, and no pager for one page"));
    } else {
        r.record("hud", false, format!("missing: {}", missing.join(", ")));
    }
}

pub(crate) async fn core_loop(a: &Admin, t: &Target, r: &mut Report) {
    match moved(a).await {
        Ok(d) => r.record("move", true, d),
        Err(e) => r.record("move", false, e),
    }
    match acted(a, t).await {
        Ok(d) => r.record("act", true, d),
        Err(e) => r.record("act", false, e),
    }
    hud(a, r).await;
}
