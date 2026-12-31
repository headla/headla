//! The scroll area of a list ends on a whole row (issue #947), and no header, page-size select or activity cell is cut short
//! (review of #109): on the activity list and the content list, at 1440 x 900 and 1280 x 800,
//! the bottom of the scroll area is at a row's bottom edge (1 px at most), and stays so after the list is scrolled by one row.
//! The closest step is `layout` (`lists_fill`, the same lists, one rule for their width); this rule is about their height and needs the
//! window sizes and the scrolling of its own, so it is a file of its own.

use crate::driver::Admin;
use crate::must_measure::measured;
use crate::target::{Request, Target};
use serde_json::json;

crate::steps::auto_step!("table-rows", 406, |c, r| {
    if let Some(admin) = c.admin {
        let token = c.target.admin().await;
        let mut ids = vec![];
        let result = match seed(c.target, token.as_deref(), &mut ids).await {
            Ok(()) => whole_rows(admin).await,
            Err(e) => Err(e),
        };
        for id in &ids {
            c.target.call(Request::new("DELETE", &format!("/items/articles/{id}")).token(token.as_deref())).await;
        }
        match result {
            Ok(d) => r.record("table-rows", true, d),
            Err(e) => r.record("table-rows", false, format!("{e} (at {})", admin.path().await)),
        }
    }
});

/// Articles the step adds, so the content list always has more rows than one window shows (the demo has few); thrown away at the end.
const EXTRA_ARTICLES: usize = 30;

/// Add the articles as the admin, pushing each id on `ids` as soon as it exists, so a failure half-way still gets cleaned up.
async fn seed(t: &Target, token: Option<&str>, ids: &mut Vec<String>) -> Result<(), String> {
    for n in 0..EXTRA_ARTICLES {
        let body = json!({"title": format!("Row check {n}"), "slug": format!("row-check-{n}"), "status": "draft"});
        let r = t.call(Request::new("POST", "/items/articles").token(token).body(body)).await;
        if r.status != 200 && r.status != 201 {
            return Err(format!("adding article {n}: {} {}", r.status, r.text));
        }
        ids.push(r.data()["id"].to_string());
    }
    Ok(())
}

/// The lists, each with the row that shows when it is ready.
const LISTS: [(&str, &str); 2] = [
    ("/admin/activity", "activity-row"),
    ("/admin/content/articles", "item-row"),
];

/// The distance (px) from the bottom of the scroll area's visible rows to the nearest row's bottom edge, then after one row of scrolling,
/// as `shown, after`; `no scroll area` or `fits` (all rows show: nothing is cut).
const CUT: &str = "(() => { const s = document.querySelector('[data-testid=table-card] .dt-scroll'); if (!s) return 'no scroll area'; \
    if (s.scrollHeight <= s.clientHeight + 1) return 'fits'; \
    const row = s.querySelector('.dt-body-row'); \
    const gap = () => { const bar = s.offsetHeight - s.clientHeight, edge = s.getBoundingClientRect().bottom - bar; \
      return Math.min(...[...s.querySelectorAll('.dt-body-row')].map(r => Math.abs(r.getBoundingClientRect().bottom - edge))); }; \
    const first = gap(); s.scrollTop += row.getBoundingClientRect().height; \
    return first.toFixed(1) + ', ' + gap().toFixed(1); })()";

/// The texts of the list that end in "…" though they should show whole (reviews of issue #109): a column header (its label measured
/// itself, as an ellipsis may come from its box), the page-size select, every number ID, and on the activity list every cell of the first rows
/// (its values are short: a time, a chip, a collection, an id, a name).
fn cut_texts(cells: bool) -> String {
    format!("(() => {{ const card = document.querySelector('[data-testid=table-card]'); if (!card) return []; \
        const all = [...card.querySelectorAll('.dt-head-row *, [data-testid=page-size] *')]; \
        if ({cells}) all.push(...[...card.querySelectorAll('.dt-body-row')].slice(0, 5).flatMap(r => [...r.querySelectorAll('*')])); \
        const over = e => e.scrollWidth > e.clientWidth + 1; \
        const cut = all.filter(e => e.offsetParent && e.children.length === 0 \
          && ((over(e) && getComputedStyle(e).textOverflow === 'ellipsis') || (e.closest('.dt-cell') && over(e.closest('.dt-cell'))))); \
        const heads = [...card.querySelectorAll('.dt-head-row .dt-label')].filter(e => e.offsetParent && over(e)); \
        const ids = [...card.querySelectorAll(\"[id$='-c-id'].numeric\")].filter(c => c.offsetParent && [c, ...c.querySelectorAll('*')].some(over)); \
        return [...cut, ...heads, ...ids].map(e => e.textContent.trim()).filter(t => t).slice(0, 5); }})()")
}

/// The name the row edge check gives in its "measured nothing" faults.
const EDGE_CHECK: &str = "the row edge check";

/// What is wrong with the answer of `CUT` for one list in one window. A list whose rows all fit (`fits`) measured no row edge, so it fails
/// at every window size, also at 1280 px (issue #1245): the step adds the articles that make the list scroll.
fn edge_fault(gaps: &str) -> Option<String> {
    match gaps {
        "no scroll area" => measured(EDGE_CHECK, "scroll area", 0).err(),
        "fits" => measured(EDGE_CHECK, "row beyond the window", 0).err(),
        _ if gaps.split(", ").any(|g| g.parse::<f64>().map_or(true, |v| v.is_nan() || v > 1.0)) => {
            Some(format!("the scroll area ends {gaps} px from a row's bottom edge (shown, after one row)"))
        }
        _ => None,
    }
}

async fn whole_rows(a: &Admin) -> Result<String, String> {
    let mut seen = vec![];
    for (w, h) in [(1440, 900), (1280, 800)] {
        a.resize(w, h).await?;
        for (path, ready) in LISTS {
            a.goto(path).await?;
            a.wait(&format!("[data-testid={ready}]")).await?;
            // The default page of 10 rows fits one window; the biggest page makes the scroll area carry rows beyond the window.
            if a.count("[data-testid=page-size]").await != 0 {
                a.choose("[data-testid=page-size]", "100").await?;
            }
            a.settled().await?;
            if let Some(file) = crate::env::review_shot(&format!("table-rows-{}-{w}", path.rsplit('/').next().unwrap_or("list"))) {
                a.screenshot(&file).await?;
            }
            let cut: Vec<String> = a.eval(&cut_texts(path == "/admin/activity")).await?;
            if !cut.is_empty() {
                return Err(format!("{path} at {w} x {h}: these texts are cut short: {cut:?}"));
            }
            let gaps: String = a.eval(CUT).await?;
            if let Some(fault) = edge_fault(&gaps) {
                return Err(format!("{path} at {w} x {h}: {fault}"));
            }
            seen.push(format!("{path} {w}x{h}: {gaps}"));
        }
    }
    a.resize(1280, 800).await?;
    Ok(seen.join("; "))
}

#[cfg(test)]
mod tests {
    use super::edge_fault;

    // No closest test: this crate has no test of `table-rows`, whose rule was only ever run in the browser.
    #[test]
    fn a_list_that_fits_measured_no_row_edge_and_fails_at_every_window() {
        assert_eq!(edge_fault("fits").as_deref(), Some("the row edge check measured nothing: no row beyond the window on the page"));
        assert_eq!(edge_fault("no scroll area").as_deref(), Some("the row edge check measured nothing: no scroll area on the page"));
        assert_eq!(edge_fault("0.0, 0.5"), None);
        assert_eq!(edge_fault("1.0, 1.0"), None, "1 px is allowed");
        assert!(edge_fault("0.0, 1.5").is_some_and(|f| f.contains("0.0, 1.5")));
        assert!(edge_fault("NaN, 0.0").is_some(), "an answer that is no number is a fault");
    }
}
