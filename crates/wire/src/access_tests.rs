//! Tests of the shapes of the access domain.

use super::*;
use crate::testing::round_trip;

/// What the server answered, recorded.
const ROLE: &str = r#"{"id":"0190a4f2-7c1e-7b3a-9d2f-5e6a7b8c9d0e","key":"editor","name":"Editor","description":"Writes content","is_superuser":false,"built_in":false,"users":["3f2a","9c1d"],"require_two_factor":false,"admin_access":true,"ip_allow":["203.0.113.0/24"],"access_policies":["5b1e"]}"#;
const GRANT: &str = r#"{"id":4,"role":"anon","collection":"authors","privilege":"select","effect":"allow","columns":["id","name","bio"]}"#;
const ALL_COLUMNS: &str = r#"{"id":5,"role":"editor","collection":"articles","privilege":"select","effect":"allow","columns":null}"#;
const PRESETS: &str = r#"{"id":6,"role":"editor","collection":"articles","privilege":"insert","effect":"allow","columns":null,"presets":{"status":"draft"}}"#;
const POLICY: &str = r#"{"id":2,"role":"anon","collection":"articles","privilege":"select","name":"published only","using":{"status":{"_eq":"published"}},"check":null}"#;

#[test]
fn a_role_is_read_and_written_as_the_server_wrote_it() {
    let r: Role = round_trip(ROLE);
    assert_eq!(
        (r.name.as_str(), r.users.len(), r.built_in),
        ("Editor", 2, false)
    );
    assert!(r.admin_access);
    assert_eq!(r.ip_allow, ["203.0.113.0/24"]);
    assert_eq!(r.based_on, None);
    assert_eq!(r.access_policies, ["5b1e"]);
    let based = ROLE.replace(
        r#""access_policies""#,
        r#""based_on":"3f2a","access_policies""#,
    );
    let based: Role = round_trip(&based);
    assert_eq!(based.based_on.as_deref(), Some("3f2a"));
}

#[test]
fn an_access_policy_is_read_and_written_as_the_server_wrote_it() {
    let p: AccessPolicy = round_trip(
        r#"{"id":"5b1e","name":"Reviewing","description":"Reads the drafts","roles":["3f2a"]}"#,
    );
    assert_eq!((p.id.as_str(), p.name.as_str()), ("5b1e", "Reviewing"));
    assert_eq!(p.description, "Reads the drafts");
    assert_eq!(p.roles, ["3f2a"]);
}

#[test]
fn a_grant_has_columns_or_all_of_them() {
    let g: Grant = round_trip(GRANT);
    assert_eq!(g.columns.as_deref().map(<[String]>::len), Some(3));
    let all: Grant = round_trip(ALL_COLUMNS);
    assert!(all.columns.is_none() && all.presets.is_none());
    let filling: Grant = round_trip(PRESETS);
    assert_eq!(
        filling.presets.map(|p| p["status"].clone()),
        Some(Value::from("draft"))
    );
}

#[test]
fn a_row_policy_carries_its_filters_as_documents() {
    let p: Policy = round_trip(POLICY);
    assert_eq!(
        p.using.as_ref().map(|u| u["status"]["_eq"].clone()),
        Some(Value::from("published"))
    );
    assert!(p.check.is_none());
}

#[test]
fn a_role_id_reads_as_its_name_or_as_none() {
    let roles = vec![Role {
        id: "r1".into(),
        key: None,
        name: "Editor".into(),
        ..Role::default()
    }];
    assert_eq!(role_name(&roles, "r1"), Some("Editor"));
    assert_eq!(role_name(&roles, "r9"), None);
}

#[test]
fn bodies_are_written_without_what_they_do_not_set() {
    let change = RoleChange {
        require_two_factor: Some(true),
        admin_access: Some(false),
        ip_allow: Some(vec![]),
        ..RoleChange::default()
    };
    assert_eq!(
        serde_json::to_string(&change).unwrap(),
        r#"{"ip_allow":[],"require_two_factor":true,"admin_access":false}"#
    );
    for (based_on, written) in [
        (Some("author".to_string()), r#"{"based_on":"author"}"#),
        (None, r#"{"based_on":null}"#),
    ] {
        let change = RoleChange {
            based_on: Some(based_on),
            ..RoleChange::default()
        };
        assert_eq!(round_trip::<RoleChange>(written), change);
    }
    let new = NewRole {
        name: "Staff".into(),
        ..NewRole::default()
    };
    assert_eq!(
        serde_json::to_string(&new).unwrap(),
        r#"{"name":"Staff","description":""}"#
    );
    let based = NewRole {
        based_on: Some("author".into()),
        ..new.clone()
    };
    assert_eq!(
        serde_json::to_string(&based).unwrap(),
        r#"{"name":"Staff","description":"","based_on":"author"}"#
    );
    let shoppers = NewRole {
        admin_access: Some(false),
        ip_allow: Some(vec!["::1".into()]),
        ..new
    };
    assert_eq!(
        serde_json::to_string(&shoppers).unwrap(),
        r#"{"name":"Staff","description":"","admin_access":false,"ip_allow":["::1"]}"#
    );
}

// Closest test: `bodies_are_written_without_what_they_do_not_set` above; with the body of a grant it is longer than a function may be.
#[test]
fn a_grant_body_names_its_presets_only_when_they_change() {
    let grant = GrantBody {
        role: "r".into(),
        collection: "c".into(),
        privilege: "select".into(),
        effect: "allow".into(),
        columns: None,
        presets: None,
    };
    assert_eq!(
        serde_json::to_string(&grant).unwrap(),
        r#"{"role":"r","collection":"c","privilege":"select","effect":"allow","columns":null}"#
    );
    let cleared = GrantBody {
        presets: Some(None),
        ..grant
    };
    let text = serde_json::to_string(&cleared).unwrap();
    assert!(
        text.ends_with(r#""columns":null,"presets":null}"#),
        "{text}"
    );
    assert_eq!(serde_json::from_str::<GrantBody>(&text).unwrap(), cleared);
}
