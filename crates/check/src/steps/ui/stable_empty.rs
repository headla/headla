//! The empty-list rule of the `shift` step (issues #1212, #1360): on a tablet, a list with no header and no rows does not scroll sideways. The
//! lists of a run are never empty (revoked tokens and finished jobs stay in them), so the Running and Queued tabs of the jobs are measured too,
//! and the rule fails when no list at all was empty, so it cannot lose its measuring unnoticed.

use super::stable::{measure, LISTS};
use crate::driver::Admin;

/// How far a list with no header and no rows scrolls sideways, in pixels: its message has no columns to make room for (issue #1212); -1 for a list
/// with rows.
const EMPTY_OVER: &str = "(() => { const s = document.querySelector('[data-testid=table-card] .dt-scroll'); \
  return s.querySelector('.dt-row') ? -1 : s.scrollWidth - s.clientWidth; })()";

/// True once the answer for `tab` is on the page: the tab is selected, nothing loads, and the list is the empty message or has only rows in that
/// state. The table keeps the old rows while it reads again, so rows and a quiet skeleton alone do not prove the new tab's answer.
fn tab_loaded(tab: &str) -> String {
    format!(
        "(() => {{ if (document.querySelector('[data-testid=tab-{tab}]')?.getAttribute('aria-selected') !== 'true' || document.querySelector('[data-testid=table-loading]')) return false; \
         const rows = [...document.querySelectorAll('[data-testid=job-row]')]; \
         if (!rows.length) return !!document.querySelector('[data-testid=empty-state]'); \
         return rows.every(r => r.querySelector('[data-testid=job-state]')?.getAttribute('data-code') === '{tab}'); }})()"
    )
}

/// The Running and Queued tabs of the jobs list: the tokens and the jobs lists of the run are never empty (revoked tokens and finished jobs stay in
/// them), but a job is rarely in these states, and a tab that nothing narrows shows the bare message like an empty list does (issue #1360).
/// Opens `/admin/jobs` and returns the first of the two tabs that does not scroll sideways at 768 px and is blank; an error when one scrolls.
async fn empty_job_tab(a: &Admin) -> Result<Option<&'static str>, String> {
    for tab in ["running", "queued"] {
        a.goto("/admin/jobs").await?;
        a.wait("[data-testid=jobs-table]").await?;
        a.click(&format!("[data-testid=tab-{tab}]")).await?;
        a.wait_until("the tab to load", &tab_loaded(tab)).await?;
        a.settled().await?;
        let over: i64 = a.eval(EMPTY_OVER).await?;
        if over > 0 {
            return Err(format!("the {tab} tab of the jobs, empty, scrolls {over}px sideways at 768 px"));
        }
        if over == 0 {
            return Ok(Some(if tab == "running" { "/admin/jobs (Running)" } else { "/admin/jobs (Queued)" }));
        }
    }
    Ok(None)
}

/// How often the lists are opened again while none of them is empty: other steps of the run make API tokens and jobs for a while.
/// A round takes about 10 s; `popover`, `shift` and `sticky` share one time limit (`EXTRA_LIMIT`), so the rule says its own error well before it.
const EMPTY_TRIES: usize = 4;

/// On a tablet, narrower than the columns of these lists, an empty one does not scroll sideways. Returns the lists that were empty; it is an
/// error when none was, in `EMPTY_TRIES` rounds, so the rule cannot lose its measuring unnoticed (issue #1360).
pub(super) async fn empty_lists_fit(a: &Admin) -> Result<Vec<&'static str>, String> {
    a.resize(768, 1024).await?;
    let mut empty = vec![];
    for _ in 0..EMPTY_TRIES {
        for (path, row) in LISTS {
            measure(a, path, row).await?;
            let over: i64 = a.eval(EMPTY_OVER).await?;
            if over > 0 {
                return Err(format!("{path}: the empty list scrolls {over}px sideways at 768 px"));
            }
            if over == 0 {
                empty.push(path);
            }
        }
        if let Some(tab) = empty_job_tab(a).await? {
            empty.push(tab);
        }
        if !empty.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }
    a.resize(1440, 900).await?;
    some_were_empty(empty, LISTS.len())
}

/// The lists that were empty, or an error when there were none: a rule that measured no empty list measured nothing.
fn some_were_empty(empty: Vec<&'static str>, lists: usize) -> Result<Vec<&'static str>, String> {
    if empty.is_empty() {
        return Err(format!("none of the {lists} lists was empty at 768 px in {EMPTY_TRIES} rounds, so the empty-list rule measured nothing"));
    }
    Ok(empty)
}

#[cfg(test)]
mod tests {
    use super::{some_were_empty, tab_loaded};

    // No closest test: this file had none; the rule runs in the browser, this one runs its verdict.
    #[test]
    fn no_empty_list_is_an_error_and_an_empty_one_is_returned() {
        let err = some_were_empty(vec![], 5).unwrap_err();
        assert!(err.contains("none of the 5 lists") && err.contains("measured nothing"), "{err}");
        assert_eq!(some_were_empty(vec!["/admin/jobs (Queued)"], 5), Ok(vec!["/admin/jobs (Queued)"]));
    }

    // Closest test: the one above; this one reads the wait script, which needs a browser to run.
    #[test]
    fn the_tab_wait_needs_the_selected_tab_and_rows_of_its_state() {
        let js = tab_loaded("queued");
        assert!(js.contains("tab-queued") && js.contains("aria-selected") && js.contains("data-code") && js.contains("=== 'queued'"), "{js}");
        assert!(js.contains("table-loading") && js.contains("empty-state"), "{js}");
    }
}

