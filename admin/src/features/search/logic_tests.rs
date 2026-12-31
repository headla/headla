//! Tests of the global search's rules: the shortcut that opens it, moving through the hits with the arrow keys, and where a hit leads.

use super::*;
use crate::features::{files, items};
use headla_core::Key;
use headla_wire::search::{Group, Hit};
use serde_json::json;

fn group(collection: &str, keys: &[serde_json::Value]) -> Group {
    Group {
        collection: collection.into(),
        matching: keys.len() as i64,
        hits: keys
            .iter()
            .map(|k| Hit {
                key: k.clone(),
                title: "T".into(),
                snippet: None,
            })
            .collect(),
    }
}

#[test]
fn ctrl_k_and_command_k_open_the_search_and_nothing_else_does() {
    assert!(opens_search("k", true));
    assert!(opens_search("K", true), "with Shift or Caps Lock");
    assert!(!opens_search("k", false), "a plain k is typing");
    assert!(!opens_search("j", true));
}

#[test]
fn the_arrow_keys_move_through_every_hit_and_go_round_at_the_ends() {
    assert_eq!(step(None, 3, true), Some(0));
    assert_eq!(step(None, 3, false), Some(2));
    assert_eq!(step(Some(0), 3, true), Some(1));
    assert_eq!(step(Some(2), 3, true), Some(0), "past the last: the first");
    assert_eq!(
        step(Some(0), 3, false),
        Some(2),
        "before the first: the last"
    );
    assert_eq!(step(Some(1), 0, true), None, "no hit, nothing to move to");
}

#[test]
fn a_hit_leads_to_its_item_and_a_file_to_the_media_library() {
    let groups = [
        group("articles", &[json!(4), json!(9)]),
        group("files", &[json!("0f8e2c44-1b2a-4c3d-8e9f-001122334455")]),
    ];
    let all = targets(&groups);
    assert_eq!(all.len(), 3);
    assert_eq!(
        all[0],
        Some(Route::Items(items::Route::Edit(
            "articles".into(),
            Key::Number(4)
        )))
    );
    assert_eq!(
        all[1],
        Some(Route::Items(items::Route::Edit(
            "articles".into(),
            Key::Number(9)
        )))
    );
    assert_eq!(all[2], Some(Route::Files(files::Route::Library)));
    let file = targets(&[group("files", &[json!(7)])]);
    assert_eq!(file, [Some(Route::Files(files::Route::File(7)))]);
    let odd = targets(&[group("notes", &[json!(null), json!("not a key")])]);
    assert_eq!(odd, [None, None], "a key that cannot be read leads nowhere");
}

#[test]
fn the_results_page_keeps_its_text_in_the_address_and_reads_it_back() {
    assert_eq!(
        query_of("release notes & more"),
        "?search=release%20notes%20%26%20more"
    );
    assert_eq!(query_of("   "), "", "no text, no query");
    assert_eq!(text_of(&query_of("ünï \"code\"")), "ünï \"code\"");
    assert_eq!(text_of("?page=2&search=a+b"), "a b");
    assert_eq!(text_of(""), "");
    assert_eq!(text_of("?searching=x"), "", "only the key itself");
}

// Closest test: `the_arrow_keys_move_through_every_hit_and_go_round_at_the_ends`, which moves the choice; this one is which hit Enter
// opens while the hits shown may belong to an earlier text, which that test's name would not say.
#[test]
fn enter_opens_the_chosen_or_first_hit_of_the_text_in_the_box_and_nothing_while_its_hits_are_coming(
) {
    assert_eq!(opened(Some(2), 3, "launch", "launch"), Some(2));
    assert_eq!(
        opened(None, 3, "launch", "launch "),
        Some(0),
        "the first when none is chosen; spaces at the end change nothing"
    );
    assert_eq!(
        opened(Some(1), 3, "launch", "launches"),
        None,
        "the hits are of the earlier text"
    );
    assert_eq!(opened(None, 0, "launch", "launch"), None, "no hit");
}
