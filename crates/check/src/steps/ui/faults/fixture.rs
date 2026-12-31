//! A test page for the layout measuring (issue #309): a block with one fault of each rule and a block that is right. The measuring has to find
//! every rule in the first and nothing in the second, or it would pass a page whatever the page looked like.

use super::audit::{AUDIT, RULES};
use crate::driver::Admin;
use crate::must_measure::NOTHING;
use crate::steps::access::role_key;
use crate::steps::items::{list_look, table_look};

/// The faults, one for each rule, and a clean block that has the same things done right. The two blocks are measured one by one.
const FAULTY: &str = r##"
<div id="fx-faulty" style="padding:8px;font:14px sans-serif">
  <div style="display:flex;align-items:flex-start;gap:8px"><input class="input" style="height:30px;width:80px"><input class="input" style="height:44px;width:80px"></div>
  <table style="table-layout:fixed;width:400px"><tr><th data-col-kind="action" style="width:100px">A</th><th data-col-kind="action" style="width:160px">B</th></tr></table>
  <div id="fx-label" style="margin-left:0">Label</div><div data-align-with="#fx-label" style="margin-left:30px">Block</div>
  <div style="width:50px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">A text far too long for its box</div>
  <button style="width:60px;font:14px sans-serif">A button with long words</button>
  <div id="fx-box" style="width:200px;height:10px;padding-right:20px"></div><div data-align-ink-end="#fx-box" style="width:150px"><button>Ends early</button></div>
  <div id="fx-start" style="width:200px;height:10px;padding-left:0"></div><div data-align-ink="#fx-start"><button style="margin-left:11px">Starts late</button></div>
  <div dir="rtl" style="width:300px"><div id="fx-start-rtl" style="width:200px;height:10px"></div><div data-align-ink="#fx-start-rtl"><button style="margin-right:11px">Starts late on the right</button></div></div>
  <button data-same-width="fx" style="width:80px">A</button><button data-same-width="fx" style="width:120px">B</button>
  <div class="dt-scroll" style="width:100px;overflow:auto;max-height:none"><div style="width:300px">A table wider than its card</div></div>
  <div class="dt-scroll" style="width:400px;overflow:auto;max-height:none"><div class="dt-row" style="display:flex"><div class="dt-cell" style="width:60px;flex:none">Title</div><div class="dt-cell" style="width:300px;flex:none">Roomy</div></div><div class="dt-row" style="display:flex"><div class="dt-cell" style="width:60px;flex:none">A title far too long for it</div><div class="dt-cell" style="width:300px;flex:none">x</div></div></div>
  <div class="dt-scroll" style="width:400px;overflow:auto;max-height:none"><div class="dt-row" style="display:flex"><div class="dt-cell" style="width:80px;flex:none">Name</div><div class="dt-cell" style="width:300px;flex:none">Roomy</div></div><div class="dt-row" style="display:flex"><div class="dt-cell" data-layout-ok="wrap: a linked row" style="width:80px;flex:none;overflow:hidden;white-space:nowrap">A linked title far too long</div><div class="dt-cell" style="width:300px;flex:none">x</div></div></div>
  <div class="dt-scroll" style="width:400px;overflow:auto;max-height:none"><div class="dt-row" style="display:flex"><div class="dt-cell" style="width:60px;flex:none;overflow:hidden;white-space:nowrap">A heading far too long</div><div class="dt-cell" style="width:300px;flex:none">Roomy</div></div></div>
  <div dir="ltr" class="dt-grid"><div class="dt-head"><div class="dt-head-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;width:240px;padding:0 16px;box-sizing:border-box"><button class="dt-sort" type="button" style="display:flex;gap:0;width:100%;justify-content:flex-start;border:0;background:none;padding:0;font:inherit"><span class="dt-label">Views</span><span class="dt-arrow" style="width:16px;margin-inline:0 -16px">&#8593;</span></button></div></div></div><div class="dt-body"><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a></div></div><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a>1,204</div></div><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a>48</div></div></div></div>
  <div dir="rtl" class="dt-grid"><div class="dt-head"><div class="dt-head-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;width:240px;padding:0 16px;box-sizing:border-box"><button class="dt-sort" type="button" style="display:flex;gap:0;width:100%;justify-content:flex-start;border:0;background:none;padding:0;font:inherit"><span class="dt-label">Views</span><span class="dt-arrow" style="width:16px;margin-inline:0 -16px">&#8593;</span></button></div></div></div><div class="dt-body"><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a></div></div><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a>1,204</div></div><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a>48</div></div></div></div>
  <div class="field" style="width:60px"><div class="label">Body</div><div class="description">Write plain text. Signs such as bold format it.</div></div>
  <div class="field" style="width:300px"><div class="label">Body</div><div style="position:relative;top:-12px;height:30px">Toggle</div></div>
  <div class="field" style="width:300px"><div class="md-head" style="position:relative;height:40px"><div class="label">Body</div><div style="position:absolute;left:0;top:0;height:30px">Nested toggle</div></div></div>
  <div style="display:flex;flex-wrap:wrap;gap:8px;width:300px"><span style="flex:none;width:140px;height:20px"></span><span style="flex:none;width:140px;height:20px"></span><div data-align-row-end style="flex:none;width:200px;height:20px">Days</div></div>
  <div dir="rtl" style="display:flex;flex-wrap:wrap;gap:8px;width:300px"><span style="flex:none;width:140px;height:20px"></span><span style="flex:none;width:140px;height:20px"></span><div data-align-row-end style="flex:none;width:200px;height:20px">Days on the left</div></div>
  <p>Value …</p><p>Count undefined</p><p>2026-09-18T14:30</p><p>["guide","schema"]</p><p>access-note-custom</p>
  <div style="display:flex;width:200px;overflow-x:auto"><span class="badge" style="flex:none">A badge label under a sticky column at the end</span><span style="position:sticky;right:0;flex:none;width:60px;height:24px;background:#fff"></span></div>
</div>"##;

const CLEAN: &str = r##"
<div id="fx-clean" style="padding:8px;font:14px sans-serif">
  <div style="display:flex;align-items:center;gap:8px"><input class="input" style="height:36px;width:80px"><input class="input" style="height:36px;width:80px"></div>
  <table style="table-layout:fixed;width:400px"><tr><th data-col-kind="action" style="width:100px">A</th><th data-col-kind="action" style="width:100px">B</th></tr></table>
  <div id="fx-clean-label" style="margin-left:0">Label</div><div data-align-with="#fx-clean-label" style="margin-left:0">Block</div>
  <div title="A text far too long for its box" style="width:50px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">A text far too long for its box</div>
  <button style="width:200px;font:14px sans-serif">A button</button>
  <div id="fx-clean-box" style="width:200px;height:10px;padding-right:20px"></div><div data-align-ink-end="#fx-clean-box" style="width:180px;margin:0"><button style="width:180px;margin:0;padding:0;border:1px solid #888">Ends with it</button></div>
  <div id="fx-clean-start" style="width:200px;height:10px"></div><div data-align-ink="#fx-clean-start"><button style="margin:0 0 0 -7px;border:7px solid transparent">Starts at it</button></div>
  <div dir="rtl" style="width:300px"><div id="fx-clean-start-rtl" style="width:200px;height:10px"></div><div data-align-ink="#fx-clean-start-rtl"><button style="margin:0 -7px 0 0;border:7px solid transparent">Starts at it on the right</button></div></div>
  <button data-same-width="fx-clean" style="width:100px">A</button><button data-same-width="fx-clean" style="width:100px">B</button>
  <div class="dt-scroll" style="width:300px;overflow:auto;max-height:none"><div style="width:100px">A table that fits</div></div>
  <div class="dt-scroll" style="width:400px;overflow:auto;max-height:none"><div class="dt-row" style="display:flex"><div class="dt-cell" style="width:240px;flex:none">Title</div><div class="dt-cell" style="width:150px;flex:none">Roomy</div></div><div class="dt-row" style="display:flex"><div class="dt-cell" style="width:240px;flex:none">A title far too long for it</div><div class="dt-cell" style="width:150px;flex:none">x</div></div></div>
  <div dir="ltr" class="dt-grid"><div class="dt-head"><div class="dt-head-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;width:240px;padding:0 16px;box-sizing:border-box"><button class="dt-sort" type="button" style="display:flex;gap:0;width:100%;justify-content:flex-end;border:0;background:none;padding:0;font:inherit"><span class="dt-label">Views</span><span class="dt-arrow" style="width:16px;margin-inline:0 -16px">&#8593;</span></button></div></div></div><div class="dt-body"><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a></div></div><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a>1,204</div></div><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a>48</div></div></div></div>
  <div dir="rtl" class="dt-grid"><div class="dt-head"><div class="dt-head-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;width:240px;padding:0 16px;box-sizing:border-box"><button class="dt-sort" type="button" style="display:flex;gap:0;width:100%;justify-content:flex-end;border:0;background:none;padding:0;font:inherit"><span class="dt-label">Views</span><span class="dt-arrow" style="width:16px;margin-inline:0 -16px">&#8593;</span></button></div></div></div><div class="dt-body"><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a></div></div><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a>1,204</div></div><div class="dt-body-row" style="display:flex;width:240px"><div class="numeric" style="flex:none;position:relative;width:240px;padding:0 16px;box-sizing:border-box;display:flex;justify-content:flex-end"><a class="dt-row-link" style="position:absolute;inset:0"></a>48</div></div></div></div>
  <div class="field" style="width:300px"><div class="label">Code</div><div data-layout-ok="overlap: a touch box" style="position:relative;top:-12px;height:30px">Link</div></div>
  <div class="field" style="width:300px"><div class="label">Body</div><div class="description">Write plain text.</div><div style="height:30px">Toggle</div></div>
  <div class="field" style="width:300px"><div class="md-head" style="display:flex;justify-content:space-between"><div class="label">Body</div><div style="height:30px">Nested toggle</div></div></div>
  <div style="display:flex;flex-wrap:wrap;gap:8px;width:300px"><span style="flex:none;width:140px;height:20px"></span><span style="flex:none;width:140px;height:20px"></span><div data-align-row-end style="flex:none;width:288px;height:20px">Days</div></div>
  <div dir="rtl" style="display:flex;flex-wrap:wrap;gap:8px;width:300px"><span style="flex:none;width:140px;height:20px"></span><span style="flex:none;width:140px;height:20px"></span><div data-align-row-end style="flex:none;width:288px;height:20px">Days on the left</div></div>
  <p>Value picked</p>
  <div style="display:flex;width:300px;overflow-x:auto"><span class="badge" style="flex:none">A badge in the open</span><span style="position:sticky;right:0;flex:none;width:60px;height:24px;margin-left:auto;background:#fff"></span></div>
  <div style="display:flex;width:200px;overflow-x:auto"><span style="flex:none;width:150px"></span><span class="badge" style="flex:none">Wholly under it</span><span style="position:sticky;right:0;flex:none;width:60px;height:24px;background:#fff"></span></div>
</div>"##;

/// A word shortened inside brackets, as the Arabic activity line writes an id (issue #380): the ellipsis ends the word, no value is missing.
/// The clean block cannot take it: its own test says it has no ellipsis at all.
const SHORTENED: &str = r##"<div id="fx-shortened"><p>Admin User: deleted (01a246f2…)</p></div>"##;

/// Put the two blocks in the page, measure each, and take them out again.
async fn measure(a: &Admin, html: &str, id: &str) -> Result<Vec<String>, String> {
    a.eval::<bool>(&format!(
        "(() => {{ document.body.insertAdjacentHTML('beforeend', {html:?}); return true; }})()"
    ))
    .await?;
    let found: Result<Vec<String>, String> = a
        .eval(&format!(
            "{AUDIT}(document.getElementById({id:?}))"
        ))
        .await;
    a.eval::<bool>(&format!(
        "(() => {{ document.getElementById({id:?}).replaceWith(); return true; }})()"
    ))
    .await?;
    found
}

/// The rules that the faults of a list belong to.
fn rules_of(found: &[String]) -> Vec<&'static str> {
    RULES
        .into_iter()
        .filter(|r| found.iter().any(|f| f.starts_with(&format!("{r}: "))))
        .collect()
}

/// A filter that fits on the row of the others: the wrapped rule has nothing to measure here, and has to say so (issue #1208).
const ONE_ROW: &str = r##"<div id="fx-one-row" style="display:flex;gap:8px;width:300px"><span style="flex:none;width:140px;height:20px"></span><div data-align-row-end style="flex:none;width:100px;height:20px">Days</div></div>"##;

/// The wrapped blocks are counted (two in the clean block, which was measured last, none on one row), and a part that is not on the page is a
/// fault, so a check of the filters that measured nothing cannot pass (issue #1208).
async fn row_ends_are_counted(a: &Admin) -> Result<(), String> {
    const COUNT: &str = "window.__rowEndsMeasured ?? -1";
    let clean: i32 = a.eval(COUNT).await?;
    measure(a, ONE_ROW, "fx-one-row").await?;
    let one_row: i32 = a.eval(COUNT).await?;
    if (clean, one_row) != (2, 0) {
        return Err(format!("the layout check counted {clean} wrapped blocks in the clean block (2 are there) and {one_row} on one row (none has wrapped)"));
    }
    let missing: Vec<String> = a.eval(&super::scope_of(&["scope:#fx-not-there"])).await?;
    if !missing.iter().any(|f| f.contains("#fx-not-there") && f.contains("is not on the page")) {
        return Err(format!("the layout check measured a part that is not on the page: {missing:?}"));
    }
    Ok(())
}

/// The look checks of other steps that loop over rows, boxes or cells, with the name each gives itself (issue #1245).
fn look_scripts() -> Vec<(&'static str, String)> {
    vec![
        ("the preview button rule", table_look::EYE_FAULTS.to_string()),
        ("the table look check, wide", table_look::wide_faults()),
        ("the table look check, phone", table_look::phone_faults()),
        ("the related item check", list_look::IDS.to_string()),
        ("the role details check", role_key::LOOK.to_string()),
    ]
}

/// A page with none of the elements they measure (the sign-in page has no list and no role): every script fails and says it
/// measured nothing, so a page that lost its rows cannot pass them.
async fn empty_page_fails(a: &Admin) -> Result<(), String> {
    for (name, script) in look_scripts() {
        let answer: serde_json::Value = a.eval(&script).await?;
        if !answer.to_string().contains(NOTHING) {
            return Err(format!("{name} passed a page with nothing to measure: {answer}"));
        }
    }
    Ok(())
}

/// Every rule finds its fault in the faulty block, and each kind of fault that shares a rule with another is found too.
async fn faulty_is_found(a: &Admin) -> Result<(), String> {
    let faulty = measure(a, FAULTY, "fx-faulty").await?;
    let missed: Vec<&str> = RULES
        .into_iter()
        .filter(|r| !rules_of(&faulty).contains(r))
        .collect();
    if !missed.is_empty() {
        return Err(format!(
            "the layout check missed the faults of the rules {missed:?} on its test page: {faulty:?}"
        ));
    }
    // A date and a list as the server writes them are not words (issue #995).
    for raw in ["2026-09-18T14:30", "[\"guide\",\"schema\"]"] {
        if !faulty.iter().any(|f| f.contains(raw)) {
            return Err(format!("the layout check did not find {raw} shown as text on its test page: {faulty:?}"));
        }
    }
    // The header whose words end away from its numbers, in a left-to-right and in a right-to-left page (issue #995).
    if faulty.iter().filter(|f| f.contains("where its numbers end")).count() < 2 {
        return Err(format!("the layout check did not find both headers (left-to-right and right-to-left) that end away from their numbers on its test page: {faulty:?}"));
    }
    // The covering block is a fault of the rule that names it: text under another element is cut off, whatever the reason.
    if !faulty.iter().any(|f| f.contains("is covered by")) {
        return Err(format!("the layout check did not find the badge that a block covers on its test page: {faulty:?}"));
    }
    // A wrapped block narrower than the row above it (issue #1167), in a left-to-right and in a right-to-left page (issue #1208).
    if faulty.iter().filter(|f| f.contains("where the row above it ends")).count() < 2 {
        return Err(format!("the layout check did not find both wrapped blocks (left-to-right and right-to-left) that are narrower than the row above them on its test page: {faulty:?}"));
    }
    // The two marks added for issue #1061: a block that ends before its element's content, and buttons of one kind of different widths.
    for part in ["where the content of", "have different widths", "scrolls sideways", "cuts the text of", "cuts the heading"] {
        if !faulty.iter().any(|f| f.contains(part)) {
            return Err(format!("the layout check did not find \"{part}\" on its test page: {faulty:?}"));
        }
    }
    // The block that starts late on the right of a right-to-left page (issue #1306) is named in its own fault, not only the left-to-right ones.
    if !faulty.iter().any(|f| f.contains("where the content of") && f.contains("Starts late on the right")) {
        return Err(format!("the layout check did not find the block that starts late on the right of a right-to-left page: {faulty:?}"));
    }
    for (what, word) in [("a hint squeezed to one word per line", "hint"), ("a toggle over its label", "lies over")] {
        if !faulty.iter().any(|f| f.contains(word)) {
            return Err(format!("the layout check did not find {what} on its test page: {faulty:?}"));
        }
    }
    if !faulty.iter().any(|f| f.contains("lies over") && f.contains("Nested toggle")) {
        return Err(format!("the layout check did not find a toggle over the label inside the head of a Markdown field: {faulty:?}"));
    }
    Ok(())
}

/// Check the measuring on the test page: every rule finds its fault, and the clean block has none.
pub(super) async fn check(a: &Admin) -> Result<String, String> {
    faulty_is_found(a).await?;
    let clean = measure(a, CLEAN, "fx-clean").await?;
    if !clean.is_empty() {
        return Err(format!("the layout check found faults on the clean block of its test page: {clean:?}"));
    }
    row_ends_are_counted(a).await?;
    empty_page_fails(a).await?;
    super::ids_fixture::ids_are_judged(a).await?;
    let shortened = measure(a, SHORTENED, "fx-shortened").await?;
    if !shortened.is_empty() {
        return Err(format!("the layout check took a word shortened in brackets for a missing value: {shortened:?}"));
    }
    Ok(format!(
        "its test page fails with every rule ({}) and its clean block has no fault",
        RULES.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_read_from_the_start_of_each_fault() {
        let found = vec![
            "rows: a has fields of different heights".to_string(),
            "text: p shows \"…\"".to_string(),
        ];
        assert_eq!(rules_of(&found), ["rows", "text"]);
        assert!(rules_of(&[]).is_empty());
    }

    // The closest test is the one above; it names the rules of the audit, and this one the five look checks of other steps that the empty page tries (issue #1245).
    #[test]
    fn every_look_check_that_loops_is_tried_on_a_page_with_nothing_to_measure() {
        let names: Vec<&str> = look_scripts().iter().map(|(n, _)| *n).collect();
        assert_eq!(names.len(), 5);
        for (name, script) in look_scripts() {
            assert!(script.contains(NOTHING), "{name} has no \"measured nothing\" answer");
        }
    }

    #[test]
    fn the_test_page_has_a_fault_for_each_rule_and_the_clean_block_has_none_of_them() {
        for marker in ["height:30px", "data-col-kind", "data-align-with", "text-overflow", "words", "undefined", "data-align-ink-end", "data-align-ink=", "data-align-row-end", "data-same-width", "dt-scroll", "width:60px", "top:-12px", "md-head"] {
            assert!(FAULTY.contains(marker), "no fault for {marker}");
        }
        assert!(!CLEAN.contains("undefined") && !CLEAN.contains('…'));
        assert_eq!(CLEAN.matches("data-align-ink-end").count(), 1, "the clean block has a wrapped block that ends with its row");
        for (block, text) in [("faulty", FAULTY), ("clean", CLEAN)] {
            assert_eq!(text.matches("data-align-row-end").count(), 2, "the {block} block has a wrapped block in both directions");
        }
        assert_eq!(CLEAN.matches("data-align-ink=").count(), 2, "the clean block has a button drawn from where its content starts, from the left and from the right (issues #1168, #1306)");
    }

    // Issue #995. The closest test is the one above; it counts markers only, and this one holds both blocks to the markup of the real
    // table (sort button, label, arrow, row link) in both directions: the faulty header ends away from its numbers, the clean one at them.
    #[test]
    fn the_number_headers_of_the_test_page_have_the_markup_of_the_table_and_the_fault_is_in_the_faulty_block_only() {
        for part in ["dt-sort", "dt-label", "dt-arrow", "dt-row-link", "dir=\"rtl\"", "dir=\"ltr\""] {
            assert!(FAULTY.contains(part) && CLEAN.contains(part), "{part}");
        }
        for part in ["dt-grid", "dt-head\"", "dt-body\""] {
            assert!(FAULTY.contains(part) && CLEAN.contains(part), "the wrapper {part} of the real table");
        }
        assert_eq!(FAULTY.matches("justify-content:flex-start").count(), 2, "two headers that start away from their numbers");
        assert_eq!(CLEAN.matches("justify-content:flex-start").count(), 0);
    }
}
