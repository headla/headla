//! The plain sentences about a role: one line for each collection it has anything to say about.

use super::*;
use crate::features::access::pages::roles::scope::own_rule;
use crate::features::access::pages::roles::support::grant;

fn own(coll: &str, privilege: &str) -> Policy {
    Policy {
        id: 1,
        role: "editor".into(),
        collection: coll.into(),
        privilege: privilege.into(),
        name: "own".into(),
        using: Some(own_rule("author")),
        check: None,
    }
}

fn things() -> Vec<(String, String)> {
    vec![
        ("articles".into(), "Articles".into()),
        ("authors".into(), "Authors".into()),
        ("site_settings".into(), "Site Settings".into()),
    ]
}

fn role(name: &str, superuser: bool) -> Role {
    Role {
        id: "editor".into(),
        key: None,
        name: name.into(),
        is_superuser: superuser,
        ..Role::default()
    }
}

fn all_of(coll: &str, privileges: &[&str]) -> Vec<Grant> {
    privileges
        .iter()
        .map(|p| grant(coll, p, "allow", None))
        .collect()
}

#[test]
fn all_four_actions_on_everything_is_do_everything() {
    let grants = all_of("articles", &["select", "insert", "update", "delete"]);
    assert_eq!(
        lines(("editor", "Editors"), &grants, &[], &things()),
        vec!["Editors can do everything with articles"]
    );
}

#[test]
fn actions_that_reach_the_same_items_are_one_phrase_without_the_name_again() {
    let grants = all_of("site_settings", &["select", "update"]);
    assert_eq!(
        lines(("editor", "Editors"), &grants, &[], &things()),
        vec!["Editors can see and edit all site settings"]
    );
    let three = all_of("articles", &["select", "insert", "update"]);
    assert_eq!(
        lines(("editor", "Editors"), &three, &[], &things()),
        vec!["Editors can see, add and edit all articles"]
    );
}

#[test]
fn a_role_that_reads_all_and_edits_its_own_says_both() {
    let grants = [
        grant("articles", "select", "allow", None),
        grant("articles", "update", "allow", None),
    ];
    let said = lines(
        ("editor", "Editors"),
        &grants,
        &[own("articles", "update")],
        &things(),
    );
    assert_eq!(
        said,
        vec!["Editors can see all articles and edit their own articles"]
    );
}

#[test]
fn adding_alone_is_said_as_add_and_limits_are_some() {
    let grants = [
        grant("articles", "insert", "allow", None),
        grant("articles", "select", "allow", Some(vec!["title"])),
    ];
    assert_eq!(
        lines(("editor", "Editors"), &grants, &[], &things()),
        vec!["Editors can see only some fields of articles and add articles"]
    );
}

#[test]
fn a_block_is_said_as_a_never_and_as_a_but_beside_what_is_allowed() {
    let grants = [
        grant("authors", "delete", "deny", None),
        grant("authors", "insert", "deny", None),
        grant("articles", "select", "allow", None),
        grant("articles", "delete", "deny", None),
    ];
    assert_eq!(
        lines(("editor", "Editors"), &grants, &[], &things()),
        vec![
            "Editors can see all articles but cannot delete them".to_string(),
            "Editors never add or delete authors".to_string()
        ]
    );
    // Issue #576: a deny stored on the public role no longer applies, so the plain words do not say it.
    let public: Vec<Grant> = grants
        .iter()
        .map(|g| Grant {
            role: headla_core::ANON_ROLE.into(),
            ..g.clone()
        })
        .collect();
    assert_eq!(
        lines(
            (headla_core::ANON_ROLE, "Visitors"),
            &public,
            &[],
            &things()
        ),
        vec!["Visitors can see all articles".to_string()]
    );
}

#[test]
fn a_collection_with_nothing_has_no_line() {
    assert!(lines(("editor", "Editors"), &[], &[], &things()).is_empty());
    let other = [Grant {
        role: "author".into(),
        ..grant("articles", "select", "allow", None)
    }];
    assert!(lines(("editor", "Editors"), &other, &[], &things()).is_empty());
}

// Issue #1471. The closest test is `the_heading_is_only_for_a_superuser_or_a_role_with_nothing` below; it cannot be extended, because the
// heading stands in place of the lines, and this is the line that stands beside them.
#[test]
fn the_bases_whose_levels_count_are_named() {
    let base = |names: &[&str]| base_line(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
    assert_eq!(base(&[]), None);
    assert_eq!(
        base(&["Author"]).as_deref(),
        Some("What is set on Author counts here too.")
    );
    assert_eq!(
        base(&["Lead", "Author"]).as_deref(),
        Some("What is set on Lead and Author counts here too.")
    );
}

#[test]
fn the_heading_is_only_for_a_superuser_or_a_role_with_nothing() {
    assert_eq!(heading(&role("Editor", false), "Editors", true), None);
    assert_eq!(
        heading(&role("Editor", false), "Editors", false).as_deref(),
        Some("Editors cannot use any collection yet.")
    );
    assert!(heading(&role("Admin", true), "Admins", false)
        .is_some_and(|h| h.starts_with("Admins can do everything")));
}

// The closest test is `all_four_actions_on_everything_is_do_everything`; it cannot be extended because it has one collection, and this is about
// several of them being one sentence (design review of issue #106).
#[test]
fn every_collection_that_may_be_done_everything_with_is_one_sentence() {
    let mut grants = all_of("articles", &["select", "insert", "update", "delete"]);
    grants.extend(all_of("authors", &["select", "insert", "update", "delete"]));
    grants.extend(all_of("site_settings", &["select"]));
    assert_eq!(
        lines(("editor", "Editors"), &grants, &[], &things()),
        vec![
            "Editors can do everything with articles and authors".to_string(),
            "Editors can see all site settings".to_string()
        ]
    );
}

// The closest test is `adding_alone_is_said_as_add_and_limits_are_some` (a limit in a sentence); it cannot be extended, because it has
// no rule on rows, and this one is about the words of the rule: the label of the field and the text of the value (issue #495 review).
#[test]
fn a_limit_on_rows_names_the_field_and_the_value_by_their_labels() {
    let grants = [grant("articles", "select", "allow", None)];
    let policy = Policy {
        using: Some(serde_json::json!({"status": {"_eq": "published"}})),
        ..own("articles", "select")
    };
    let said = lines_by(
        ("editor", "Editors"),
        &grants,
        &[policy],
        &things(),
        &|_, field, value| match value {
            Some(v) => v.to_uppercase(),
            None => format!("The {field}"),
        },
    );
    assert_eq!(
        said,
        vec!["Editors can see articles where The status is “PUBLISHED”"]
    );
}

// The closest test is the one above; it cannot be extended because it says the rule in English, where no name has marks (issue #1324).
#[test]
fn the_names_in_a_plain_sentence_are_set_apart_in_arabic() {
    let mut grants = all_of("articles", &["select", "insert", "update", "delete"]);
    grants.extend(all_of("authors", &["select"]));
    let policy = Policy {
        using: Some(serde_json::json!({"status": {"_eq": "published"}})),
        ..own("authors", "select")
    };
    crate::i18n::set_language("ar");
    let said = lines(("editor", "Editors"), &grants, &[policy], &things()).join("\n");
    let base = base_line(&["Reader".to_string(), "Lead".to_string()]).unwrap_or_default();
    crate::i18n::set_language("en");
    for name in ["articles", "authors", "status", "published"] {
        assert!(
            said.contains(&format!("\u{2068}{name}\u{2069}")),
            "{name}: {said}"
        );
    }
    for name in ["Reader", "Lead"] {
        assert!(
            base.contains(&format!("\u{2068}{name}\u{2069}")),
            "{name}: {base}"
        );
    }
}
