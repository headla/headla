//! What the rename panel reads from the server's answer and from what is typed.

use super::*;

#[test]
fn only_the_lists_that_have_lines_are_shown_in_a_fixed_order() {
    let impact = Impact {
        relations: vec!["posts.author points at people".into()],
        grants: vec![],
        column_grants: vec!["editor: title".into()],
        row_policies: vec!["editor: \"mine\" on posts (select)".into()],
        other: vec!["Clients have to use the new key.".into()],
    };
    let lists = impact_lists(&impact);
    let headings: Vec<&str> = lists.iter().map(|(h, _)| h.as_str()).collect();
    assert_eq!(
        headings,
        vec!["Relations", "Columns roles may use", "Row policies", "Also"]
    );
    assert_eq!(lists[0].1, vec!["posts.author points at people"]);
    assert!(impact_lists(&Impact::default()).is_empty());
}

#[test]
fn the_days_are_a_whole_number_the_server_accepts() {
    assert_eq!(days_of(" 30 "), Ok(30));
    assert_eq!(days_of("0"), Ok(0));
    assert_eq!(days_of("365"), Ok(365));
    for bad in ["", "-1", "366", "1.5", "abc"] {
        assert!(days_of(bad).is_err(), "{bad}");
    }
}
