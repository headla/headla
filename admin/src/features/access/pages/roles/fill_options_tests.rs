//! The choices of a link row of the "Fill in" block (issue #1444): a stored item is always among them.

use super::*;

fn items(names: &[(&str, &str)]) -> Vec<(String, String)> {
    names
        .iter()
        .map(|(id, l)| (id.to_string(), l.to_string()))
        .collect()
}

// No closest test: `values_tests::a_name_in_a_relation_list_has_a_number_only_when_another_item_has_the_same_name` checks the label rule alone;
// this asks which items the list of a stored preset holds.
#[test]
fn a_stored_item_past_the_first_items_is_a_choice_with_its_name() {
    let list = offered(items(&[("1", "Ann")]), items(&[("9", "Zed")]), "9");
    let ids: Vec<&str> = list.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["", "1", "9"]);
    assert_eq!(list[2].1, "Zed");
}

#[test]
fn a_stored_item_that_can_not_be_read_is_offered_by_its_key() {
    let list = offered(items(&[("1", "Ann")]), vec![], "77");
    assert_eq!(list.last(), Some(&("77".to_string(), "77".to_string())));
    // Not twice when the first items hold it, and nothing extra for a row with no value.
    assert_eq!(offered(items(&[("1", "Ann")]), vec![], "1").len(), 2);
    assert_eq!(offered(items(&[("1", "Ann")]), vec![], "").len(), 2);
}

#[test]
fn a_failed_load_still_offers_the_stored_item() {
    let list = offered(vec![], vec![], "5");
    assert_eq!(list.len(), 2);
    assert_eq!(list[1], ("5".to_string(), "5".to_string()));
}

// Closest test: `a_failed_load_still_offers_the_stored_item`, which gives the key to the read; here the item is picked after the read.
#[test]
fn an_item_picked_from_the_list_stays_a_choice_when_every_later_read_fails() {
    let read = settle(Err("down".into()), Err("down".into()), "", 1);
    let shown = with_key(read.list, "9");
    assert_eq!(shown.last(), Some(&("9".to_string(), "9".to_string())));
    // Not twice when the list holds it, and nothing extra for a row with no value.
    assert_eq!(with_key(shown.clone(), "9"), shown);
    assert_eq!(with_key(shown.clone(), ""), shown);
}

// No closest test: the others give the key as it is stored; this asks that a key typed in another form gives one choice, the stored one.
#[test]
fn a_typed_key_is_offered_as_the_row_stores_it() {
    let info = crate::app::state::FieldInfo::of_kinds("author", "m2o", &[]);
    let held = super::super::preset::fill_of(&info, "007").shown();
    let read = settle(Ok(vec![]), Ok(items(&[("7", "Ann")])), &held, 1);
    let keys: Vec<&str> = read.list.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(keys, ["", "7"]);
}

#[test]
fn two_items_with_one_name_say_their_keys() {
    let list = offered(
        items(&[("1", "Ann"), ("2", "Ann"), ("3", "Bo")]),
        vec![],
        "",
    );
    let labels: Vec<&str> = list.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(&labels[1..], ["Ann (#1)", "Ann (#2)", "Bo"]);
}

#[test]
fn a_full_list_may_have_more_until_the_most_is_reached() {
    assert!(may_have_more(200, 200, 1));
    assert!(!may_have_more(199, 200, 1));
    assert!(may_have_more(1000, 200, 5));
    assert!(!may_have_more(5000, 200, MOST_REACH));
}

// Closest test: `a_stored_item_past_the_first_items_is_a_choice_with_its_name`, which sets up the same lists; it cannot be extended because
// it calls `offered`, and this asks what `settle` counts as the size of the first request (issue #1552).
#[test]
fn the_stored_key_and_the_looked_up_item_do_not_make_a_list_look_full() {
    let first: Vec<(String, String)> = (1..200)
        .map(|n| (n.to_string(), format!("Item {n}")))
        .collect();
    let got = settle(Ok(first), Ok(items(&[("900", "Far")])), "900", 1);
    assert_eq!(got.list.len(), 201, "none, 199 items and the looked-up one");
    assert_eq!(got.fetched, 199);
    assert!(!may_have_more(got.fetched, 200, 1));
    let unread = settle(Ok(items(&[("1", "Ann")])), Ok(vec![]), "77", 1);
    assert_eq!((unread.fetched, unread.list.len()), (1, 3));
}

#[test]
fn a_failed_request_is_kept_and_the_stored_item_is_still_offered() {
    let first = settle(Err("down".into()), Ok(vec![]), "5", 1);
    assert!(first.failed);
    assert_eq!(first.list[1], ("5".to_string(), "5".to_string()));
    let by_key = settle(Ok(items(&[("1", "Ann")])), Err("down".into()), "9", 1);
    assert!(by_key.failed);
    assert!(!settle(Ok(vec![]), Ok(vec![]), "", 1).failed);
}

// No closest test: nothing tests the control a row of the block draws; this asks which control a link gets.
#[test]
fn a_one_to_one_link_gets_the_plain_relation_control_with_all_its_choices() {
    let mut info = crate::app::state::FieldInfo::of_kinds("author", "o2o", &[]);
    info.control = "linked-item".into();
    info.required = true;
    let f = FillField {
        info,
        person: false,
        now: false,
    };
    let shown = control_for(&f, 450);
    assert_eq!(shown.control, "relation");
    assert!(!shown.required);
    assert_eq!(shown.relation_limit(), 450);
    assert_eq!(control_for(&f, 3).relation_limit(), 200);
}
