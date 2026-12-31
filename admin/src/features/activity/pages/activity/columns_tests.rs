//! The activity table's columns on a phone: When and Action are drawn, the others are in the second lines of the When cell (issue 409).

use super::*;

#[test]
fn on_a_phone_only_when_and_action_are_drawn() {
    // Closest existing: the `mod tests` of `rows.rs` covers the rows' text; it sits at the 300-line limit, so the columns are tested here.
    let cols = columns(&["login".to_string()]);
    let hidden: Vec<&str> = cols
        .iter()
        .filter(|c| c.hidden_on_phone)
        .map(|c| c.key.as_str())
        .collect();
    assert_eq!(hidden, ["collection", "item", "user", "ip_address"]);
    let drawn: Vec<&str> = cols
        .iter()
        .filter(|c| !c.hidden_on_phone && c.visible)
        .map(|c| c.key.as_str())
        .collect();
    assert_eq!(drawn, ["timestamp", "action"]);
}

#[test]
fn the_action_column_is_as_wide_as_the_chips_of_the_page_and_the_keys_do_not_depend_on_them() {
    // Closest: the test above, which reads the same `columns`; it checks which columns a phone draws, not their widths (issue #438).
    crate::app::labels::register_all();
    let width = |actions: &[&str]| {
        let list: Vec<String> = actions.iter().map(|a| a.to_string()).collect();
        let cols = columns(&list);
        cols.iter()
            .find(|c| c.key == "action")
            .map(|c| c.min)
            .unwrap_or(0)
    };
    assert_eq!(width(&["login"]), badge_width(&["login"]));
    assert_eq!(width(&[]), badge_width(&ACTIONS));
    assert!(
        width(&["login_failed"]) > width(&["login"]),
        "a longer chip makes a wider column"
    );
    // The table state is keyed by these, so paging or filtering never reshuffles the columns.
    let keys = |actions: &[String]| {
        columns(actions)
            .iter()
            .map(|c| c.key.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&[]), keys(&["delete".to_string()]));
}

#[test]
fn spare_width_goes_to_by_so_by_sits_next_to_a_short_item_and_when_is_never_squeezed() {
    // Closest: the test above, which reads the same `columns`; it checks the Action width, this one which columns share the spare width.
    let grows: Vec<String> = columns(&[])
        .iter()
        .filter(|c| c.grow)
        .map(|c| c.key.clone())
        .collect();
    // When is as wide as its moment with the zone (issue #109): a growing column may shrink below its minimum and cut it.
    assert_eq!(
        grows,
        ["user"],
        "Item and When are as wide as their content"
    );
}
