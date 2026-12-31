//! Tests of the resource list: the eight areas of the privileges page, in order, each with the four privileges.

use super::*;

#[test]
fn the_resources_are_the_eight_areas_in_the_order_of_the_privileges_page() {
    // Changed with issue #343: the order of the admin's navigation, the sidebar's pages (Users, Activity) and then the Settings list.
    let shown: Vec<(&str, &str)> = all().iter().map(|r| (r.id, r.label)).collect();
    assert_eq!(
        shown,
        [
            ("headla:users", "Users"),
            ("headla:activity", "Activity"),
            ("headla:schema", "Data model"),
            ("headla:roles", "Roles & permissions"),
            ("headla:tokens", "API tokens"),
            ("headla:webhooks", "Webhooks"),
            ("headla:jobs", "Background jobs"),
            ("headla:settings", "Project settings"),
        ]
    );
    for r in all() {
        assert_eq!(r.actions, super::super::PRIVILEGES, "{}", r.id);
    }
}

#[test]
fn a_link_to_the_users_is_covered_by_the_users_resource() {
    // Review of #577: a field links to `users`, and the grants that cover it are on `headla:users`.
    assert_eq!(object_of("users"), "headla:users");
    assert_eq!(object_of("articles"), "articles");
    assert_eq!(object_of("headla:users"), "headla:users");
}

#[test]
fn only_a_declared_resource_is_one() {
    assert!(is_resource("headla:users"));
    assert!(!is_resource("headla:nothing"));
    assert!(!is_resource("articles"));
}

#[test]
fn every_area_names_the_group_of_the_navigation_it_is_listed_under() {
    // Changed with issue #360: the privileges page takes its headings from the group, as the navigation does.
    let groups: Vec<(&str, &str)> = all().iter().map(|r| (r.id, r.group)).collect();
    assert_eq!(
        groups,
        [
            ("headla:users", "main"),
            ("headla:activity", "main"),
            ("headla:schema", "data"),
            ("headla:roles", "data"),
            ("headla:tokens", "developer"),
            ("headla:webhooks", "developer"),
            ("headla:jobs", "system"),
            ("headla:settings", "project"),
        ]
    );
}

// Closest existing test: `the_resources_are_the_eight_areas_in_the_order_of_the_privileges_page`, which holds the ids and labels to a
// written list; this one holds the fields to what the settings service enforces, so it needs a change of every setting.
/// Issue #1095: the list of the settings is the one the settings service enforces: the names a read shows and the names a change of every
/// setting touches.
#[test]
fn the_settings_declare_the_fields_their_service_enforces() {
    use crate::settings::{
        sections, Settings, SettingsPatch, FIELDS, PRIVATE_FIELDS, PUBLIC_FIELDS,
    };
    let sorted = |mut names: Vec<&'static str>| {
        names.sort_unstable();
        names
    };
    let declared = sorted(
        find("headla:settings")
            .map(|r| r.columns_for("update").to_vec())
            .unwrap_or_default(),
    );
    let read = PUBLIC_FIELDS
        .iter()
        .chain(&PRIVATE_FIELDS)
        .copied()
        .collect();
    assert_eq!(declared, sorted(read), "what a read shows");
    let mut every = Settings::default().to_json(&FIELDS);
    if let Some(body) = every.as_object_mut() {
        body.remove("smtp_password_set");
        body.insert("smtp_password".into(), "a password".into());
        let keys: usize = sections::shared()
            .all()
            .iter()
            .map(|s| s.keys().len())
            .sum();
        assert_eq!(body.len(), keys, "the change names every key");
    }
    let touched = SettingsPatch::from_json(&every).map(|p| p.fields());
    assert_eq!(touched.map(sorted), Ok(declared), "what a change touches");
}

// The closest test, `the_settings_declare_the_fields_their_service_enforces`, was part of this one until the second list of the people made
// it too long (issue #1142).
/// The people (held to what is read and changed of a person by the tests of `services/src/users`) and the project settings have field
/// rules, each for the privileges its service applies a list to.
#[test]
fn every_area_declares_its_fields_or_none() {
    for r in all() {
        // Issue #1140: the settings service applies a list to reading and changing, the only two things done to settings; the people
        // service to reading (issue #1142) and to adding and changing (issue #1141) a person.
        let applies: &[(&str, usize)] = match r.id {
            "headla:settings" => &[("select", 20), ("update", 20)],
            "headla:users" => &[("select", 8), ("insert", 6), ("update", 6)],
            _ => &[],
        };
        assert_eq!(r.columns.is_empty(), applies.is_empty(), "{}", r.id);
        for privilege in super::super::PRIVILEGES {
            let want = applies.iter().find(|(p, _)| *p == privilege);
            let mut names = r.columns_for(privilege).to_vec();
            assert_eq!(
                names.len(),
                want.map_or(0, |(_, n)| *n),
                "{} {privilege}",
                r.id
            );
            names.sort_unstable();
            names.dedup();
            assert_eq!(
                names.len(),
                r.columns_for(privilege).len(),
                "{} {privilege}: a name twice",
                r.id
            );
        }
    }
    let people = |privilege: &str, field: &str| {
        find("headla:users").is_some_and(|r| r.columns_for(privilege).contains(&field))
    };
    assert!(people("select", "last_access") && !people("update", "last_access"));
    assert!(people("insert", "password") && !people("select", "password"));
}
