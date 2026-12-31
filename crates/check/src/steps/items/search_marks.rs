//! Issue #105 in the browser: typing two words in the search box of the articles list finds the articles that have both (in any order, not
//! together) and marks the matching text in their rows, and a word that no article has leaves no row.

use crate::driver::Admin;
use crate::report::Report;

crate::steps::auto_step!("search-marks", 398, |c, r| {
    if let Some(admin) = c.admin {
        search_marks(admin, r).await;
    }
});

const SEARCH: &str = "[data-testid=search]";
const ROWS: &str = "[data-testid=item-row]";

/// Two words that are in the title of one demo article apart from each other: the row is found and both words are marked.
async fn two_words(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles").await?;
    a.wait(ROWS).await?;
    let before = a.count(ROWS).await;
    a.type_into(SEARCH, "content headless").await?;
    // The marks show on the rows of the last answer before the found rows replace them: wait for the narrowed list (issue #473).
    let rows = wait_narrowed(a, before, &["content", "headless"]).await?;
    // The padding of a mark would move its first letter off the column's edge.
    let padded: bool = a.eval("[...document.querySelectorAll('[data-testid=item-row] mark')].some(m => parseFloat(getComputedStyle(m).paddingLeft) > 0)").await?;
    if padded {
        return Err("a marked word has padding, so its text moves off the column edge".into());
    }
    // Issue #292: the search names the locale of the browser, so a typed day is read in the order the date inputs show.
    let named: bool = a.eval("performance.getEntriesByType('resource').some(e => e.name.includes('/items/articles?') && e.name.includes('search=') && /[?&]locale=[a-zA-Z]/.test(e.name))").await?;
    if !named {
        return Err("the search of the list does not name the locale of the browser".into());
    }
    Ok(format!(
        "two words found {rows} of {before} articles and marked both in their rows"
    ))
}

/// A word that no article has leaves no row.
async fn nothing(a: &Admin) -> Result<String, String> {
    a.type_into(SEARCH, " zebrafish").await?;
    a.wait_until(
        "no rows",
        "document.querySelectorAll('[data-testid=item-row]').length === 0",
    )
    .await?;
    Ok("a word no article has left no row".into())
}

/// The clear button inside the search box removes the search in one press: the box empties, the rows come back and the focus stays in the box.
async fn clear(a: &Admin) -> Result<String, String> {
    a.wait("[data-testid=search-clear]").await?;
    a.click("[data-testid=search-clear]").await?;
    a.wait_until(
        "the search emptied and the rows back",
        "document.querySelector('[data-testid=search]').value === '' && document.querySelectorAll('[data-testid=item-row]').length > 1",
    )
    .await?;
    let focused: String = a.eval("document.activeElement && document.activeElement.dataset.testid || ''").await?;
    if focused != "search" {
        return Err(format!("after the clear button the focus is on {focused:?}"));
    }
    Ok("the clear button removed the search and kept the focus in the box".into())
}

/// The Include in search switch says what it does, and the switches of the second column start at one edge (Required, Unique, Hidden,
/// Include in search and Read-only are in a grid of two columns).
async fn field_switches(a: &Admin) -> Result<String, String> {
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=fields-table]").await?;
    a.click("[data-testid=new-field]").await?;
    a.wait("[data-testid=field-searchable]").await?;
    let hint: bool = a.eval("[...document.querySelectorAll('.description')].some(d => d.textContent.replace(/[\\u2066-\\u2069]/g, '').includes('Searching the Articles list also looks in this field.'))").await?;
    if !hint {
        let texts: Vec<String> = a.eval("[...document.querySelectorAll('.description')].map(d => d.textContent)").await?;
        return Err(format!("the Include in search switch has no hint line; the hints are {texts:?}"));
    }
    let label = a.text("[data-testid=field-searchable]").await?;
    let row: bool = a.eval("(() => { const s = document.querySelector('[data-testid=field-searchable]'); return !!s && s.closest('.switch-grid') === null; })()").await?;
    if !row {
        return Err("Include in search is in the grid, not on its own row".into());
    }
    if !label.contains("Include in search") {
        return Err(format!("the switch says {label:?}"));
    }
    let lefts: Vec<f64> = a.eval("[...document.querySelectorAll('.switch-grid > .switch')].map(s => Math.round(s.getBoundingClientRect().left))").await?;
    // The grid: Required, Unique / Hidden in tables, Read-only in the form. Include in search is a full row under it.
    if lefts.len() != 4 || lefts[0] != lefts[2] || lefts[1] != lefts[3] || lefts[0] == lefts[1] {
        return Err(format!("the switches start at {lefts:?}, not in two columns"));
    }
    a.click("[data-testid=field-modal] .modal-foot .btn-default").await?;
    a.wait_until("the dialog to close", "!document.querySelector('[data-testid=field-modal]')").await?;
    Ok("the Include in search switch has its hint, and the switches sit in two columns with shared edges".into())
}

/// The aria-checked state of a switch of the field dialog.
fn switch_is(testid: &str, on: bool) -> String {
    format!("document.querySelector('[data-testid={testid}]')?.getAttribute('aria-checked') === '{on}'")
}

/// Issue #430: hiding a searched field in its dialog switches Include in search off as well (a hidden key is never guessed by a search).
async fn hiding_switches_search_off(a: &Admin) -> Result<String, String> {
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=field-edit-title]").await?;
    a.click("[data-testid=field-edit-title]").await?;
    a.wait_until("the title searched", &switch_is("field-searchable", true)).await?;
    a.click("[data-testid=field-hidden]").await?;
    a.wait_until("hidden and no longer searched", &format!("{} && {}", switch_is("field-hidden", true), switch_is("field-searchable", false)))
        .await?;
    a.click("[data-testid=field-modal] .modal-foot .btn-default").await?;
    a.wait_until("the dialog to close", "!document.querySelector('[data-testid=field-modal]')").await?;
    Ok("hiding the title in its dialog switched Include in search off".into())
}

/// What the rows of the list show at one look: the words each row marks, one entry per row.
#[derive(serde::Deserialize, Debug, Clone, PartialEq)]
struct Look {
    rows: Vec<Vec<String>>,
}

/// Has the search answered (issue #473)? The list is narrowed (some rows, fewer than `before`) and every row marks each of
/// `words`. The rows of the last answer mark the typed words before the found rows replace them, and the answer to the first
/// word alone (typed one key at a time) marks that word in every row, so marks in the whole list do not say the answer has come.
fn narrowed(look: &Look, before: usize, words: &[&str]) -> bool {
    let rows = &look.rows;
    !rows.is_empty()
        && rows.len() < before
        && rows.iter().all(|r| words.iter().all(|w| r.iter().any(|m| m == w)))
}

/// One look at the rows, as a [`Look`].
const LOOK: &str = "(() => ({ rows: [...document.querySelectorAll('[data-testid=item-row]')].map(r => \
    [...r.querySelectorAll('mark')].map(m => m.textContent.toLowerCase())) }))()";

/// Wait until the list has answered the search of `words` and shows the same answer at two looks in a row (a later answer
/// would change it). A wait that runs out says what the rows showed last.
async fn wait_narrowed(a: &Admin, before: usize, words: &[&str]) -> Result<usize, String> {
    let last = std::cell::RefCell::new(None::<Look>);
    let found = crate::wait::until("the list narrowed by the search", crate::driver::WAIT, || async {
        let now: Look = a.eval(LOOK).await.ok()?;
        let held = last.replace(Some(now.clone())).as_ref() == Some(&now);
        (held && narrowed(&now, before, words)).then_some(now.rows.len())
    })
    .await;
    found.map_err(|e| match last.take() {
        Some(l) => format!("two words: {} of {before} rows, marking {:?}; {e}", l.rows.len(), l.rows),
        None => e,
    })
}

pub(crate) async fn search_marks(a: &Admin, r: &mut Report) {
    let outcome = async {
        Ok::<String, String>(format!(
            "{}; {}; {}; {}; {}",
            two_words(a).await?,
            nothing(a).await?,
            clear(a).await?,
            field_switches(a).await?,
            hiding_switches_search_off(a).await?
        ))
    }
    .await;
    match outcome {
        Ok(d) => r.record("search-marks", true, d),
        Err(e) => r.record(
            "search-marks",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest existing test: `wait::tests::the_wait_ends_when_the_condition_holds_and_returns_what_was_found`. It tests the
    // generic wait, not what this step counts as an answer to its search, so it cannot be extended.
    fn look(rows: &[&[&str]]) -> Look {
        Look { rows: rows.iter().map(|r| r.iter().map(|m| m.to_string()).collect()).collect() }
    }

    const WORDS: [&str; 2] = ["content", "headless"];
    const BOTH: &[&str] = &["content", "headless"];

    #[test]
    fn the_rows_of_the_last_answer_with_the_new_marks_are_not_the_answer() {
        // The run of 6 Dec: all 7 rows still there, the one that has both words already marked.
        assert!(!narrowed(&look(&[&["headless", "content"], &[], &[], &[], &[], &[], &[]]), 7, &WORDS));
    }

    #[test]
    fn an_answer_to_part_of_the_words_or_no_rows_is_not_the_answer() {
        assert!(!narrowed(&look(&[&["content"], &["content"], &["content"]]), 7, &WORDS), "only the first word was asked");
        assert!(!narrowed(&look(&[]), 7, &WORDS), "the list is empty while it loads");
        assert!(!narrowed(&look(&[BOTH, &[]]), 7, &WORDS), "a row marks nothing");
    }

    #[test]
    fn a_narrowed_list_where_one_row_marks_only_the_first_word_is_not_the_answer() {
        // Review of #473: typed one key at a time, the list briefly answers "content" alone. Its article with both words
        // marks both, the others mark only "content"; the list as a whole marks both words, but it is not the answer.
        assert!(!narrowed(&look(&[BOTH, &["content"]]), 7, &WORDS));
        assert!(!narrowed(&look(&[&["content", "content"], &["headless", "content"]]), 7, &WORDS));
    }

    #[test]
    fn a_narrowed_list_that_marks_both_words_in_every_row_is_the_answer() {
        assert!(narrowed(&look(&[&["headless", "content"]]), 7, &WORDS));
        assert!(narrowed(&look(&[BOTH, &["content", "headless", "content"]]), 7, &WORDS));
    }
}
