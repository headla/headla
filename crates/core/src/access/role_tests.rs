//! Tests of the fixed built-in role ids and role keys. A new role's id (a random UUID version 4) is tested in
//! `a_new_role_gets_a_random_uuid_version_4_id` (services), where it is made.

use super::*;

#[test]
fn the_built_in_ids_are_fixed_uuids_and_the_keys_are_words() {
    assert!(is_uuid(ANON_ROLE) && is_uuid(AUTHENTICATED_ROLE));
    assert_ne!(ANON_ROLE, AUTHENTICATED_ROLE);
    assert_eq!((ANON_KEY, AUTHENTICATED_KEY), ("anon", "authenticated"));
    assert!(check_key(ANON_KEY).is_ok() && check_key(AUTHENTICATED_KEY).is_ok());
}

#[test]
fn uuids_are_recognised_only_in_canonical_form() {
    assert!(is_uuid("3f2a1c0e-9b7d-4e5f-8a6b-1c2d3e4f5a6b"));
    assert!(!is_uuid("3F2A1C0E-9B7D-4E5F-8A6B-1C2D3E4F5A6B"));
    assert!(!is_uuid("editor"));
    assert!(!is_uuid("3f2a1c0e9b7d4e5f8a6b1c2d3e4f5a6b"));
}

#[test]
fn keys_are_checked_and_a_uuid_is_never_a_key() {
    assert_eq!(check_key(" editor ").as_deref(), Ok("editor"));
    assert_eq!(
        check_key("content-editor_2").as_deref(),
        Ok("content-editor_2")
    );
    for bad in [
        "",
        "1editor",
        "Editor",
        "has space",
        "x/y",
        &"a".repeat(KEY_MAX + 1),
    ] {
        assert!(check_key(bad).is_err(), "{bad}");
    }
    assert!(check_key("3f2a1c0e-9b7d-4e5f-8a6b-1c2d3e4f5a6b").is_err());
}

#[test]
fn a_role_is_named_by_its_id_or_its_key() {
    let role = Role {
        id: "3f2a1c0e-9b7d-4e5f-8a6b-1c2d3e4f5a6b".into(),
        key: Some("editor".into()),
        name: "Editor".into(),
        description: String::new(),
        is_superuser: false,
        require_two_factor: false,
        admin_access: true,
        based_on: None,
        ip_allow: vec![],
    };
    assert!(role.is_named("editor") && role.is_named(&role.id));
    assert!(!role.is_named("Editor") && !role.is_named("author"));
    assert!(!role.built_in());
    assert!(!role.is_administrator());
    // The built-in Administrator role is the one superuser, keyed `administrator`, and is assigned like any role (issue #508).
    let admin = Role::administrator(&role.id);
    assert!(admin.is_administrator() && admin.is_superuser && admin.is_named("administrator"));
    assert!(!admin.built_in());
    // A role made a superuser by the old switch is not the Administrator role: the key decides, not the flag.
    let old_switch = Role {
        is_superuser: true,
        ..role.clone()
    };
    assert!(!old_switch.is_administrator());
}

// Issue #1119. The closest test is `a_role_is_named_by_its_id_or_its_key` above, which builds a role in code; this one reads a stored one.
#[test]
fn a_role_stored_without_the_admin_switch_has_it_on() {
    let read = |text: &str| {
        serde_json::from_str::<Role>(text)
            .map(|r| r.admin_access)
            .ok()
    };
    assert_eq!(read(r#"{"id":"r","name":"Editor"}"#), Some(true));
    let off = r#"{"id":"r","name":"Shopper","admin_access":false}"#;
    assert_eq!(read(off), Some(false));
    assert!(Role::administrator("a").admin_access);
}
