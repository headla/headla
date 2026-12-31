//! The related item check on planted tables (issue #1360): a list whose rows have a title and no author cell, a list with `Name #1` in its
//! author cell, a bare id in it, and a clean one. `IDS` has to answer each as the real list would; the empty page (`fixture.rs`) proves only
//! the first "measured nothing" answer.

use crate::driver::Admin;
use crate::must_measure::NOTHING;
use crate::steps::items::list_look::IDS;

/// A planted list: one row with the given cells, each `(id suffix, text)`; the author cell's id ends in `-c-author` as the real one's does.
fn table(id: &str, cells: &[(&str, &str)]) -> String {
    let cells: String = cells
        .iter()
        .map(|(suffix, text)| format!(r#"<div class="dt-cell" id="{id}-c-{suffix}">{text}</div>"#))
        .collect();
    format!(r#"<div id="{id}" data-testid="items-table"><div data-testid="item-row">{cells}</div></div>"#)
}

/// What `IDS` answers on `html` put in the page, and the page as it was again.
async fn answer(a: &Admin, html: &str, id: &str) -> Result<String, String> {
    a.eval::<bool>(&format!("(() => {{ document.body.insertAdjacentHTML('beforeend', {html:?}); return true; }})()")).await?;
    let found: Result<serde_json::Value, String> = a.eval(IDS).await;
    a.eval::<bool>(&format!("(() => {{ document.getElementById({id:?}).replaceWith(); return true; }})()")).await?;
    Ok(found?.to_string())
}

/// A title-only row measured nothing, a `#<id>` after a name and a bare id in the author cell are reported, a named author is not.
pub(super) async fn ids_are_judged(a: &Admin) -> Result<(), String> {
    let cases = [
        ("fx-ids-title", vec![("title", "First"), ("slug", "first")], Some("no author cell")),
        ("fx-ids-hash", vec![("title", "First"), ("author", "Name #1")], Some("Name #1")),
        ("fx-ids-bare", vec![("title", "First"), ("author", "12")], Some("12")),
        ("fx-ids-clean", vec![("title", "First"), ("author", "Name")], None),
    ];
    for (id, cells, expect) in cases {
        let got = answer(a, &table(id, &cells), id).await?;
        let ok = match expect {
            Some(part) => got.contains(part) && (part != "no author cell" || got.contains(NOTHING)),
            None => got == "[]",
        };
        if !ok {
            return Err(format!("the related item check answered {got} on the planted list {id} (expected {expect:?})"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::table;

    // Closest test: `the_test_page_has_a_fault_for_each_rule...` in `fixture.rs` (markers of the planted blocks); this one holds the planted list to the real ids.
    #[test]
    fn a_planted_list_has_the_rows_and_the_author_id_of_the_real_one() {
        let html = table("t", &[("title", "A"), ("author", "B #1")]);
        assert!(html.contains(r#"data-testid="items-table""#) && html.contains(r#"data-testid="item-row""#));
        assert!(html.contains(r#"id="t-c-author""#) && html.contains(r#"class="dt-cell""#) && html.contains("B #1"));
    }
}
