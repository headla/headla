//! Tests of the "Policies" block of a role (issue #1369): which roles show it, and which policies are listed and offered.
//!
//! The closest tests are the "Based on" tests in `base_tests.rs` (`the_base_options_leave_out_self_built_in_and_administrator`); they
//! cannot be extended: they know roles that can be a base, and nothing of access policies.

use super::*;

fn policy(id: &str) -> AccessPolicy {
    AccessPolicy {
        id: id.into(),
        name: id.to_uppercase(),
        ..AccessPolicy::default()
    }
}

#[test]
fn the_built_in_roles_show_no_policies_section() {
    let made = Role {
        id: "writer".into(),
        ..Role::default()
    };
    let built_in = Role {
        built_in: true,
        ..made.clone()
    };
    let superuser = Role {
        is_superuser: true,
        ..made.clone()
    };
    let named_admin = Role {
        key: Some("administrator".into()),
        ..made.clone()
    };
    assert!(policies_shown(&made));
    assert!(!policies_shown(&built_in));
    assert!(!policies_shown(&superuser));
    assert!(!policies_shown(&named_admin));
}

#[test]
fn attached_policies_are_listed_and_the_others_offered() {
    let role = Role {
        access_policies: vec!["b".into(), "gone".into()],
        ..Role::default()
    };
    let all = [policy("a"), policy("b"), policy("c")];
    let names = |v: Vec<&AccessPolicy>| v.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    // An id that names no policy is not listed; the select offers each policy that is not attached.
    assert_eq!(names(attached(&role, &all)), ["b"]);
    assert_eq!(names(attachable(&role, &all)), ["a", "c"]);
}

/// Closest test: the "Based on" tests in `base_tests.rs` — they check which roles can be a base, not words, so the help texts get their own.
#[test]
fn the_help_names_the_level_that_wins_as_the_table_does() {
    use crate::i18n::bundle::Catalogue;
    for (tag, text) in [
        ("en", include_str!("../../../../../locales/en.ftl")),
        ("ar", include_str!("../../../../../locales/ar.ftl")),
    ] {
        let cat = Catalogue::parse(text).expect("locale parses");
        let blocked = cat.get("access-level-blocked").expect("level word");
        for key in ["access-policies-help", "access-details-based-on-help"] {
            let help = cat.format_in(tag, key, &[("base", "Editor")]);
            // The table calls the level that wins "Blocked"; "No" there only means no grant.
            assert!(help.contains(blocked), "{tag} {key}: {help}");
        }
    }
    let en = Catalogue::parse(include_str!("../../../../../locales/en.ftl")).expect("en parses");
    for key in ["access-policies-help", "access-details-based-on-help"] {
        assert!(
            en.format(key, &[("base", "Editor")])
                .ends_with("What is Blocked there stays blocked."),
            "{key}"
        );
    }
}
