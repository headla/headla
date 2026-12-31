//! Tests of the project-wide search's pure part: how many hits a collection gives, the line of text around a match, and a hit from a row.
// Closest tests: the `segments` tests of `items/search_tests.rs`, which mark a whole text; these cut a line around the first match and build a hit
// of the project-wide search, a module of its own in the `search` domain.

use super::*;
use serde_json::json;

fn terms(input: &str) -> Vec<String> {
    crate::items::search::terms(input)
}

/// A snippet whose widening to whole words never ends holds the whole run. A new test: the closest is
/// `a_snippet_is_the_line_around_the_first_match_with_its_cut_ends_shown`, but a test cannot stop its own call once it loops, so only a
/// watchdog beside it turns the loop into a failure. Its name sorts first.
#[test]
fn a_bounded_time_is_enough_to_cut_every_snippet() {
    headla_testroot::watchdog::finishes_within(10, "the snippet", || {
        let long = "Headla keeps every word. The quick brown fox jumps over the lazy dog, and then it runs far away.";
        for (term, around) in [("lazy", 20), ("headla", 10), ("away", 3), ("zebra", 5)] {
            snippet(long, &terms(term), around);
        }
    });
}

#[test]
fn the_hits_of_a_collection_are_five_unless_asked_and_never_more_than_twenty() {
    assert_eq!(per_collection(None), Ok(5));
    assert_eq!(per_collection(Some("1")), Ok(1));
    assert_eq!(per_collection(Some("20")), Ok(20));
    for bad in ["0", "21", "-1", "x", "", "5.5"] {
        assert!(
            matches!(per_collection(Some(bad)), Err(ApiError::InvalidQuery(m)) if m.contains("limit")),
            "{bad}"
        );
    }
}

#[test]
fn a_snippet_is_the_line_around_the_first_match_with_its_cut_ends_shown() {
    let long = "Headla keeps every word. The quick brown fox jumps over the lazy dog, and then it runs far away into the woods.";
    assert_eq!(
        snippet(long, &terms("lazy"), 20).as_deref(),
        Some("… brown fox jumps over the lazy dog, and then it runs …"),
        "whole words on each side, an ellipsis where text was left out"
    );
    assert_eq!(
        snippet("A short note about Rust", &terms("rust"), 40).as_deref(),
        Some("A short note about Rust"),
        "a text that fits is whole, and case does not matter"
    );
    assert_eq!(
        snippet(long, &terms("headla"), 10).as_deref(),
        Some("Headla keeps every …"),
        "no ellipsis before the start"
    );
    assert_eq!(
        snippet(long, &terms("zebra"), 20),
        None,
        "no match, no snippet"
    );
    assert_eq!(snippet("", &terms("a"), 20), None);
    assert_eq!(
        snippet("Ünïcode wörds stay whole", &terms("wörds"), 4).as_deref(),
        Some("Ünïcode wörds stay …"),
        "cut between characters, never inside one, and widened to the start"
    );
}

// Closest test: `a_snippet_is_the_line_around_the_first_match_with_its_cut_ends_shown`, whose cuts all fall between words; these texts have no
// place to cut between words (issue #1231), and with them that test would pass the 50-line limit.
#[test]
fn a_snippet_of_a_text_without_spaces_is_cut_inside_the_word() {
    let run = |n: usize| "é".repeat(n);
    let side = run(2 * AROUND);
    let cut = |text: String| snippet(&text, &terms("needle"), AROUND);
    let half = 500_000;
    assert_eq!(
        cut(format!("{}needle{}", run(half), run(half))),
        Some(format!("… {side}needle{side} …")),
        "in the middle: twice the characters around it on each side, and both cuts shown"
    );
    assert_eq!(
        cut(format!("needle{}", run(2 * half))),
        Some(format!("needle{side} …")),
        "at the start"
    );
    assert_eq!(
        cut(format!("{}needle", run(2 * half))),
        Some(format!("… {side}needle")),
        "at the end"
    );
    assert_eq!(
        cut(format!("{side}needle{side}")),
        Some(format!("{side}needle{side}")),
        "a text that just fits is whole"
    );
    assert_eq!(
        cut(format!("before {side}needle{side} after")),
        Some(format!("… {side}needle{side} …")),
        "the longest word that is kept whole"
    );
    let word = run(AROUND + 5);
    assert_eq!(
        cut(format!(" {word}needle")),
        Some(format!("… {word}needle")),
        "the line starts after the space, which counts as left out"
    );
    let prose = "We describe an uncharacteristically long word before the needle and then another internationalization after it here.";
    assert_eq!(
        cut(prose.to_string()).as_deref(),
        Some("… uncharacteristically long word before the needle and then another internationalization after …"),
        "prose is still cut between words, long ones too"
    );
}

#[test]
fn a_hit_names_its_item_by_the_title_and_shows_where_another_field_matched() {
    let row = json!({"id": 7, "title": "Release notes", "body": "We fixed the importer and the search.", "views": 3});
    let fields = ["title".to_string(), "body".to_string()];
    let found = hit(&row, Some("title"), &fields, &terms("importer"));
    assert_eq!(found.key, json!(7));
    assert_eq!(found.title, "Release notes");
    assert_eq!(
        found.snippet.as_deref(),
        Some("We fixed the importer and the search.")
    );
    let in_title = hit(&row, Some("title"), &fields, &terms("release"));
    assert_eq!(in_title.snippet, None, "the title already shows the match");
    let both =
        json!({"id": 8, "title": "Release notes", "body": "This release fixed the importer."});
    let in_both = hit(&both, Some("title"), &fields, &terms("release"));
    assert_eq!(
        in_both.snippet, None,
        "the title shows the match, so another field that matches too gives no line"
    );
    let no_title = hit(
        &json!({"id": "a1", "body": null}),
        None,
        &fields,
        &terms("x"),
    );
    assert_eq!(
        (no_title.title.as_str(), no_title.snippet),
        ("a1", None),
        "no title: the key"
    );
    let empty = hit(
        &json!({"id": 2, "title": "  "}),
        Some("title"),
        &fields,
        &terms("x"),
    );
    assert_eq!(empty.title, "2", "an empty title is never shown");
}

// Closest test: `a_hit_names_its_item_by_the_title_and_shows_where_another_field_matched`, whose titles are all short; with the long ones
// (issue #1264) it would pass the 50-line limit.
#[test]
fn a_long_title_is_cut_and_a_match_behind_the_cut_gives_a_line_of_it() {
    let fields = ["body".to_string(), "title".to_string()];
    let found = |title: String, searched: &[String], input: &str| {
        let row = json!({"id": 1, "title": title, "body": "The body has a needle too."});
        let hit = hit(&row, Some("title"), searched, &terms(input));
        (hit.title, hit.snippet)
    };
    let run = |n: usize| "é".repeat(n);
    let cut = format!("{}…", run(199));
    assert_eq!(
        found(run(200), &fields, "é"),
        (run(200), None),
        "a title at the limit is whole"
    );
    assert_eq!(
        found(run(201), &fields, "é"),
        (cut.clone(), None),
        "one character more is cut and marked, and still shows the match"
    );
    assert_eq!(
        found(format!("{} {}", run(198), run(9)), &fields, "é").0,
        format!("{}…", run(198)),
        "no space before the mark"
    );
    let behind = format!("{}needle", run(300));
    let line = Some(format!("… {}needle", run(80)));
    assert_eq!(
        found(behind.clone(), &fields, "needle"),
        (cut.clone(), line),
        "a match behind the cut gives a line of the title, before one of another field"
    );
    assert_eq!(
        found(format!("{}needle", run(196)), &fields, "needle"),
        (
            format!("{}nee…", run(196)),
            Some(format!("… {}needle", run(80)))
        ),
        "a match the cut goes through is not shown by the title"
    );
    assert_eq!(
        found(behind, &fields[..1], "needle"),
        (cut, Some("The body has a needle too.".to_string())),
        "a title the search does not look at gives no line"
    );
}

// Closest test: `a_long_title_is_cut_and_a_match_behind_the_cut_gives_a_line_of_it`, which searches one term at a time; it is full (50 lines).
#[test]
fn a_key_that_stands_in_for_the_title_is_cut_there_and_never_shown_as_the_key() {
    let run = |n: usize| "é".repeat(n);
    let key = hit(&json!({"id": run(201)}), None, &[], &terms("x"));
    assert_eq!(
        (key.key, key.title),
        (json!(run(201)), format!("{}…", run(199))),
    );
}

// Closest test: `a_long_title_is_cut_and_a_match_behind_the_cut_gives_a_line_of_it`, which searches one term at a time; it is full (50 lines).
#[test]
fn a_term_found_only_behind_the_cut_of_a_title_gives_a_line_of_it_beside_a_term_that_is_shown() {
    let fields = ["title".to_string()];
    let title = format!("plan {} launch", "x ".repeat(150));
    let row = json!({"id": 1, "title": title});
    let found = hit(&row, Some("title"), &fields, &terms("launch plan"));
    assert!(found.title.starts_with("plan x") && found.title.ends_with('…'));
    let line = found.snippet.unwrap_or_default();
    assert!(line.contains("launch"), "the hidden term is shown: {line}");
    let both = hit(
        &json!({"id": 1, "title": "plan launch"}),
        Some("title"),
        &fields,
        &terms("launch plan"),
    );
    assert_eq!(
        both.snippet, None,
        "a title that shows every term needs no line"
    );
}

// Closest test: `a_term_found_only_behind_the_cut_of_a_title_gives_a_line_of_it_beside_a_term_that_is_shown`, which has no `body` field: here the
// hidden term lies in another field and the line must show it, not repeat the term the title shows; and an uncut title that shows only some terms.
#[test]
fn the_other_fields_of_a_row_are_searched_for_the_terms_the_title_does_not_show() {
    let fields = ["title".to_string(), "body".to_string()];
    let title = format!("plan {}", "x ".repeat(150));
    let body = format!(
        "A plan comes first. {}Then the launch day follows.",
        "word ".repeat(40)
    );
    let row = json!({"id": 1, "title": title, "body": body});
    let found = hit(&row, Some("title"), &fields, &terms("launch plan"));
    assert!(found.title.ends_with('…') && found.title.starts_with("plan x"));
    let line = found.snippet.unwrap_or_default();
    assert!(line.contains("launch"), "the hidden term is shown: {line}");
    let some = hit(
        &json!({"id": 1, "title": "plan", "body": "the launch day"}),
        Some("title"),
        &fields,
        &terms("launch plan"),
    );
    assert_eq!(
        some.snippet, None,
        "an uncut title that shows a term needs no line"
    );
    // The key stands in for a missing title: a term it shows is still looked for in the fields, since no title field shows it.
    let keyed = hit(
        &json!({"id": "plan", "body": "the plan is here"}),
        None,
        &fields[1..],
        &terms("launch plan"),
    );
    assert_eq!(keyed.snippet.as_deref(), Some("the plan is here"));
}
