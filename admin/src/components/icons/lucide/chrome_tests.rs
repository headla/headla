//! Tests that the shapes of the chrome's icons are the ones of the pinned Lucide set.

use super::*;

#[test]
fn every_chrome_icon_is_the_icon_of_the_pinned_set_and_the_names_are_sorted() {
    let set =
        super::super::set::IconSet::parse(include_str!("../../../../assets/lucide/icons.json"))
            .unwrap();
    let names: Vec<&str> = CHROME.iter().map(|(n, _)| *n).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(names, sorted);
    for (name, shapes) in CHROME {
        let pinned = set.get(name).map(|i| i.inner.clone());
        assert_eq!(pinned.as_deref(), Some(*shapes), "{name}");
    }
}

#[test]
fn an_icon_that_is_not_in_the_chrome_has_no_shapes() {
    assert!(shapes("check").is_some_and(|s| s.contains("path")));
    assert_eq!(shapes("not-an-icon"), None);
}

use crate::presentation::controls::rich_text::tools::{Action, Look, Tool, GROUPS};

/// Not written as a `Look::Icon` call with a literal: that is the form the arch scan of icon names reads as a name used.
const NO_SUCH_ICON: &str = "no-such-icon";

/// The names that buttons show as an icon and the chrome does not hold (an empty button, issue #342).
fn missing_toolbar_icons(groups: &[&[Tool]]) -> Vec<&'static str> {
    groups
        .iter()
        .flat_map(|g| g.iter())
        .filter_map(|t| match t.look {
            Look::Icon(name) if shapes(name).is_none() => Some(name),
            _ => None,
        })
        .collect()
}

/// Closest test: `an_icon_that_is_not_in_the_chrome_has_no_shapes` (same lookup); it checks one icon, this walks every button of the
/// rich text toolbar (issue #618), and replaces the one-name test for Bold (issue #395).
#[test]
fn every_toolbar_icon_has_shapes_and_bold_is_an_icon() {
    assert_eq!(missing_toolbar_icons(&GROUPS), Vec::<&str>::new());
    let planted = [Tool {
        id: "x",
        name: "x",
        look: Look::Icon(NO_SUCH_ICON),
        action: Action::Link,
    }];
    assert_eq!(missing_toolbar_icons(&[&planted]), vec![NO_SUCH_ICON]);
    let bold = GROUPS
        .iter()
        .flat_map(|g| g.iter())
        .find(|t| t.id == "bold");
    assert!(matches!(bold.map(|t| t.look), Some(Look::Icon(_))));
}
