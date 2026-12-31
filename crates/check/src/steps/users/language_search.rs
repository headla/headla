//! The search of a list in the language the person chose (issue #292): a typed day is read in the order of that language, and the
//! hint of the search box writes a day in that order. Part of the languages step (`language.rs`), in a file of its own so that file
//! stays under 300 lines.

use super::language::saved_is;
use crate::driver::Admin;
use crate::target::Target;
use serde_json::Value;

/// Issue #292: the search of a list names the language the person chose (`locale=ar`), not the browser's, so a typed day is read in the
/// order of that language, and the tooltip of the box writes a day in that order (its placeholder is a plain "Search articles"). The page is loaded again once the account holds Arabic: the choice is read back from the account.
pub(crate) async fn search_in_chosen(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    saved_is(t, token, &Value::from("ar")).await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=search]").await?;
    let hint: String = a.eval("document.querySelector('[data-testid=search]').title").await?;
    if !hint.contains("29/11/2026") {
        return Err(format!("the search box tooltip is {hint:?}; wanted a day in the Arabic order (29/11/2026)"));
    }
    a.type_into("[data-testid=search]", "29/11/2026").await?;
    a.wait_until(
        "the search of the list to name the chosen language (locale=ar)",
        "performance.getEntriesByType('resource').some(e => e.name.includes('/items/articles?') && e.name.includes('search=') && /[?&]locale=ar(&|$)/.test(e.name))",
    )
    .await
}
