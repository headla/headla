//! Tests of the checked change to a grant. Those of its presets are in `presets_tests.rs`.

use super::*;
use crate::rules::test_snapshot;

/// The change that sets a grant and says nothing of its presets.
fn check(
    snap: &Snapshot,
    role: &str,
    collection: &str,
    privilege: &str,
    effect: Option<&str>,
    columns: Option<Vec<String>>,
) -> ApiResult<GrantChange> {
    let asked = GrantRequest {
        role,
        collection,
        privilege,
        effect,
        columns,
        presets: None,
    };
    GrantChange::check(snap, asked, 0)
}

#[test]
fn grants_are_checked_and_denies_drop_columns() {
    let s = test_snapshot();
    let cols = Some(vec!["title".to_string()]);
    let deny = check(
        &s,
        "author",
        "articles",
        "delete",
        Some("deny"),
        cols.clone(),
    );
    assert_eq!(deny.map(|g| g.columns).ok(), Some(None));
    let allow = check(&s, "author", "articles", "update", Some("allow"), cols);
    assert_eq!(
        allow.map(|g| g.columns).ok(),
        Some(Some(vec!["title".to_string()]))
    );
    assert!(check(&s, "ghost", "articles", "select", Some("allow"), None).is_err());
    assert!(check(&s, "author", "articles", "read", Some("allow"), None).is_err());
    assert!(check(&s, "author", "articles", "select", Some("maybe"), None).is_err());
    let bad = Some(vec!["nope".to_string()]);
    assert!(check(&s, "author", "articles", "select", Some("allow"), bad).is_err());
    assert!(check(&s, "author", "headla:users", "select", Some("allow"), None).is_ok());
    assert!(check(&s, "author", "nowhere", "select", Some("allow"), None).is_err());
    // Issue #576: everyone who signs in holds the public grants, so the public role can't hold a deny.
    let mut s = s;
    let mut anon = s.roles[0].clone();
    anon.id = ANON_ROLE.into();
    s.roles.push(anon);
    let public = |effect| check(&s, ANON_ROLE, "articles", "select", Some(effect), None);
    assert!(matches!(public("deny"), Err(ApiError::InvalidPayload(m)) if m.contains("public")));
    assert!(public("allow").is_ok());
}

// Closest test: `grants_are_checked_and_denies_drop_columns` above; it is near 50 lines and its snapshot has no grant to replace. What
// is kept is decided where the grant is stored (issue #1411): `crates/db/tests/grant_presets.rs`.
#[test]
fn a_change_that_does_not_mention_presets_never_takes_them_from_the_data_model_it_was_checked_with()
{
    let mut s = test_snapshot();
    s.grants = vec![Grant {
        presets: serde_json::json!({"title": "Old"}).as_object().cloned(),
        ..Grant::whole("author", "articles", "insert", "allow")
    }];
    for effect in [Some("allow"), Some("deny"), None] {
        let change = check(&s, "author", "articles", "insert", effect, None);
        assert_eq!(change.map(|g| g.presets), Ok(None), "{effect:?}");
    }
}

// Closest existing test of the four below (issue #1095): `grants_are_checked_and_denies_drop_columns` above, which checks grants on
// a collection and is near 50 lines, so it cannot hold the cases of the system areas.
fn on_area(area: &str, effect: &str, columns: Option<&[&str]>) -> ApiResult<GrantChange> {
    to_do("select", area, effect, columns)
}

fn to_do(
    privilege: &str,
    area: &str,
    effect: &str,
    columns: Option<&[&str]>,
) -> ApiResult<GrantChange> {
    let columns = columns.map(|c| c.iter().map(|f| f.to_string()).collect());
    let s = test_snapshot();
    check(&s, "author", area, privilege, Some(effect), columns)
}

fn refusal(r: ApiResult<GrantChange>) -> String {
    match r {
        Err(ApiError::InvalidPayload(m)) => m.to_string(),
        other => format!("not refused: {other:?}"),
    }
}

#[test]
fn a_column_list_on_an_area_without_fields_is_refused() {
    let areas = resources::all().into_iter();
    let without: Vec<&str> = areas
        .filter(|r| r.columns.is_empty())
        .map(|r| r.id)
        .collect();
    // Six since issue #1141: the people have fields, as the settings do.
    assert_eq!(without.len(), 6, "{without:?}");
    for area in without {
        let want =
            format!("\"{area}\" has no field rules, so a grant on it can't have a column list.");
        // An empty list is a list too: it would say "no field" and show every one.
        for columns in [&["first_name"][..], &["id"], &[]] {
            assert_eq!(refusal(on_area(area, "allow", Some(columns))), want);
        }
        assert_eq!(refusal(on_area(area, "deny", Some(&["first_name"]))), want);
    }
}

#[test]
fn a_column_list_with_known_fields_of_an_area_is_saved() {
    let settings = ("headla:settings", ["project_name", "smtp_host"]);
    let people = ("headla:users", ["first_name", "status"]);
    for (privilege, (area, names)) in [
        ("select", settings),
        ("update", settings),
        ("insert", people),
        ("update", people),
        ("select", ("headla:users", ["last_access", "locked_until"])),
    ] {
        let saved = to_do(privilege, area, "allow", Some(&names));
        let columns = Some(names.map(String::from).to_vec());
        assert_eq!(saved.map(|g| g.columns), Ok(columns), "{privilege} {area}");
    }
}

// Closest existing test: `a_column_list_on_an_area_without_fields_is_refused`, whose areas have no field rules for any privilege;
// here the area has them, but not for this privilege, and the message says so (issue #1140).
#[test]
fn a_column_list_for_a_privilege_without_field_rules_is_refused() {
    for (privilege, area, field) in [
        ("insert", "headla:settings", "project_name"),
        ("delete", "headla:settings", "project_name"),
        ("delete", "headla:users", "first_name"),
    ] {
        let want = format!(
            "\"{area}\" has no field rules for \"{privilege}\", so a grant of it can't have a column list."
        );
        for columns in [&[field][..], &["nope"], &[]] {
            let refused = to_do(privilege, area, "allow", Some(columns));
            assert_eq!(refusal(refused), want);
        }
        let whole = to_do(privilege, area, "allow", None);
        assert_eq!(whole.map(|g| g.columns), Ok(None), "{privilege} {area}");
    }
}

#[test]
fn an_unknown_settings_field_is_refused_and_named() {
    // `smtp_password` is what a change sends; the grant's name for it is `smtp_password_set`.
    for unknown in ["first_name", "smtp_password"] {
        let r = on_area("headla:settings", "allow", Some(&["project_name", unknown]));
        let want = format!("Field \"{unknown}\" doesn't exist in \"headla:settings\".");
        assert_eq!(refusal(r), want);
    }
}

#[test]
fn a_grant_without_a_column_list_is_saved_as_before() {
    for area in resources::all() {
        for effect in ["allow", "deny"] {
            let saved = on_area(area.id, effect, None);
            let got = saved.map(|g| (g.collection, g.effect, g.columns));
            assert_eq!(got, Ok((area.id.to_string(), Some(effect), None)));
        }
    }
}
