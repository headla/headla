//! The measuring function is text sent to the browser: every rule is in it with the words a fault starts with, the way to turn a rule off is
//! one attribute that needs a reason, and the script is one expression that answers with a list.

use super::*;

#[test]
fn every_rule_has_its_faults_in_the_script_and_the_script_names_no_other() {
    for rule in RULES {
        assert!(
            AUDIT.contains(&format!("out.push('{rule}: ")),
            "the script has no fault of the rule {rule}"
        );
    }
    let pushed = AUDIT.matches("out.push('").count();
    assert!(pushed >= RULES.len());
    for (at, _) in AUDIT.match_indices("out.push('") {
        let rule: String = AUDIT[at + 10..].chars().take_while(|c| *c != ':').collect();
        assert!(RULES.contains(&rule.as_str()), "a fault of the rule {rule}");
    }
}

#[test]
fn a_rule_is_turned_off_with_a_reason_only() {
    assert!(AUDIT.contains("data-layout-ok"));
    assert!(AUDIT.contains(".trim().length > 2"));
}

#[test]
fn the_script_measures_the_body_and_answers_with_a_list() {
    let js = script();
    assert!(js.starts_with("((root) => {") && js.ends_with("(document.body)"));
    assert!(AUDIT.contains("return [...new Set(out)]"));
}

// Issue #995. The closest test is `every_rule_has_its_faults_in_the_script_and_the_script_names_no_other`; it checks the rule words only.
// The test page itself is held in `fixture.rs`; here the script is held to measure the words and not the boxes around them.
#[test]
fn the_header_of_numbers_is_measured_by_its_words_alone_and_follows_the_direction() {
    assert!(AUDIT.contains("where its numbers end"));
    assert!(AUDIT.contains("h.querySelector('.dt-label')"), "the words of the header, not its arrow");
    assert!(AUDIT.contains("createTreeWalker(el, NodeFilter.SHOW_TEXT)"));
    assert!(AUDIT.contains("=== 'rtl'") && AUDIT.contains("r.left : r.right"));
}

// Issue #995 (review). Same closest test: the script is held to look the rows up from the grid, measure every row, and to apply the date
// pattern to words only: the full ISO time of a tooltip is on purpose.
#[test]
fn the_header_is_measured_against_every_row_of_the_grid_and_a_tooltip_may_hold_the_iso_time() {
    assert!(AUDIT.contains("head.closest('.dt-grid')") && AUDIT.contains("for (const row of rows)"));
    assert!(AUDIT.contains("window.__numbersMeasured"));
    assert!(AUDIT.contains("(a === 'placeholder' && SHOWN.test(v))"));
    assert!(!AUDIT.contains("RAW.test(v) || SHOWN"), "title and aria-label may hold an ISO time");
}

#[test]
fn a_state_with_a_scope_is_measured_in_that_part_only() {
    use super::super::scope_of;
    let scoped = scope_of(&["aside:open", "scope:.item-card"]);
    assert!(scoped.contains(AUDIT) && scoped.ends_with("(document.querySelector(\".item-card\"))"));
    assert!(!scoped.contains("document.querySelector(\".item-card\") || document.body"), "a part that is missing is not the whole page");
    assert_eq!(scope_of(&[]), script());
}

// Issue #1167. The closest test is `the_header_of_numbers_is_measured_by_its_words_alone_and_follows_the_direction` (it holds one `align`
// check to its words); it cannot be extended because it is about the header of numbers, and this check reads another attribute.
#[test]
fn a_block_of_a_wrapped_row_is_measured_against_the_row_above_it() {
    assert!(AUDIT.contains("data-align-row-end"));
    assert!(AUDIT.contains("where the row above it ends"));
    assert!(AUDIT.contains("window.__rowEndsMeasured = rowEnds"), "a step can tell that something was measured (issue #1208)");
    assert!(AUDIT.contains("out.push('align: '"), "a fault of the rule align");
}

// Issue #1168. The closest test is the one above (the end edge); the start edge is read by the same loop, so it is held to its attribute,
// its message and the left side of a transparent border.
#[test]
fn the_start_edge_of_a_control_is_measured_by_its_drawn_left_edge() {
    assert!(AUDIT.contains("['data-align-ink', false]"));
    assert!(AUDIT.contains("'Left'") && AUDIT.contains("r.left + d"));
    assert!(AUDIT.contains("' px where the content of '"));
}

// Issue #1306. The closest test is the one above (the start edge, left side); the start is the right side in a right-to-left language,
// so the loop must read the computed `direction`, and the fixture holds a faulty and a clean case drawn from the right.
#[test]
fn the_start_edge_is_the_right_side_in_a_right_to_left_language() {
    assert!(AUDIT.contains("getComputedStyle(el).direction === 'rtl'"));
    assert!(AUDIT.contains("content(target)[right ? 1 : 0]"));
}
