//! What a role change reads. The words (review of #239): `saved_words` turns a built-in role's translated words back into
//! English only when the saved role was found, and passes on a failed look-up instead of saving the translation.
//!
//! It also holds how the body of a change is read (`role_patch`).
//!
//! The closest test is `translated_role_words_sent_back_stay_english_at_the_source` in `crates/server/tests/role_list_order.rs`,
//! which sends the words through the whole app. It cannot be extended for this: the real router cannot make the look-up of the
//! saved role fail, and the merge gate's mutation run runs only the tests of the crate it changes, so `headla-api` needs its own.

use headla_api::access::dto::{role_patch, saved_words, NewRoleBody};
use headla_core::access::{Role, ANON_ROLE};
use headla_core::{ApiError, ApiResult};
use headla_services::{NewRole, RolePatch};
use serde_json::{json, Value};

fn anon() -> Role {
    Role {
        key: Some("anon".into()),
        name: "Anonymous".into(),
        description: "Visitors who are not signed in".into(),
        is_superuser: false,
        ..Role::administrator(ANON_ROLE)
    }
}

fn arabic_name() -> RolePatch {
    RolePatch {
        name: Some("مجهول".into()),
        ..Default::default()
    }
}

#[test]
fn a_built_in_role_found_gets_its_english_words_back() {
    let role = anon();
    let patch = saved_words(arabic_name(), Ok(&role)).map(|p| p.name);
    assert_eq!(patch.ok().flatten().as_deref(), Some("Anonymous"));
}

#[test]
fn a_role_that_is_not_there_is_left_to_the_change_and_any_other_failure_is_passed_on() {
    let missing = saved_words(arabic_name(), Err(ApiError::not_found("no role"))).map(|p| p.name);
    assert_eq!(missing.ok().flatten().as_deref(), Some("مجهول"));
    let failed = saved_words(arabic_name(), Err(ApiError::internal("lost the database")));
    assert_eq!(failed.map(|_| ()).map_err(|e| e.status()), Err(500));
}

/// What `POST /roles` makes of `v`: its body, read as the route reads it.
fn made(v: Value) -> ApiResult<NewRole> {
    let body: NewRoleBody = serde_json::from_value(v).expect("a wrong value is left to new_role");
    body.new_role()
}

/// Each of the `wrong` values of `field` is refused with an error on that field, in the same words for a change and a new role.
fn refused_alike(field: &str, wrong: &[Value]) {
    for value in wrong {
        let body = json!({ field: value });
        let refused = role_patch(&body).map(|_| ()).unwrap_err();
        assert_eq!(refused.field_errors()[0].field, field, "{body}");
        assert_eq!(made(body.clone()).err(), Some(refused), "{body}");
    }
}

/// Issue #1272. Closest test: `the_admin_switch_is_a_boolean_or_left_alone` below; a list has more wrong shapes than a switch.
#[test]
fn the_address_list_is_a_list_of_texts_or_left_alone() {
    let read = |v: Value| role_patch(&v).map(|p| p.ip_allow);
    assert_eq!(read(json!({"name": "Staff"})), Ok(None));
    assert_eq!(read(json!({ "ip_allow": null })), Ok(None));
    assert_eq!(read(json!({ "ip_allow": [] })), Ok(Some(vec![])));
    let list = json!({ "ip_allow": ["::1"] });
    assert_eq!(read(list), Ok(Some(vec!["::1".to_string()])));
    // The body of a new role reads the list the same way (issue #1387); without one the role has none.
    let made = |v: Value| made(v).map(|n| n.ip_allow);
    assert_eq!(made(json!({"name": "Staff"})), Ok(vec![]));
    assert_eq!(made(json!({ "ip_allow": null })), Ok(vec![]));
    assert_eq!(made(json!({ "ip_allow": ["::1"] })), Ok(vec!["::1".into()]));
    let wrong = [
        json!("::1"),
        json!([1]),
        json!([null]),
        json!(false),
        json!({}),
    ];
    refused_alike("ip_allow", &wrong);
}

// Issue #1119: the closest test, `no_body_sets_the_superuser_flag` in `src/access/dto.rs`, is about a field every body is refused for.
#[test]
fn the_admin_switch_is_a_boolean_or_left_alone() {
    let read = |v: Value| role_patch(&v).map(|p| p.admin_access);
    assert_eq!(read(json!({"admin_access": false})), Ok(Some(false)));
    assert_eq!(read(json!({"admin_access": true})), Ok(Some(true)));
    assert_eq!(read(json!({"admin_access": null})), Ok(None));
    assert_eq!(read(json!({"name": "Staff"})), Ok(None));
    // A new role may use the admin unless its body says false (issue #1461).
    let made = |v: Value| made(v).map(|n| n.admin_access);
    assert_eq!(made(json!({"admin_access": false})), Ok(false));
    assert_eq!(made(json!({"admin_access": null})), Ok(true));
    assert_eq!(made(json!({"name": "Staff"})), Ok(true));
    refused_alike("admin_access", &[json!("false"), json!(0), json!([])]);
    // The other switch of a change is read the same way; a new role has none.
    let two_factor = |v: Value| role_patch(&v).map(|p| p.require_two_factor);
    assert_eq!(
        two_factor(json!({"require_two_factor": true})),
        Ok(Some(true))
    );
    assert_eq!(two_factor(json!({"require_two_factor": null})), Ok(None));
    let refused = two_factor(json!({"require_two_factor": "true"})).unwrap_err();
    assert_eq!(refused.field_errors()[0].field, "require_two_factor");
}

/// Issue #1198. Closest existing test: `the_admin_switch_is_a_boolean_or_left_alone` above; here `null` means something else than leaving the field out.
#[test]
fn the_base_is_a_text_or_null_or_left_alone() {
    let read = |v: Value| role_patch(&v).map(|p| p.based_on);
    let author = Some("author".to_string());
    assert_eq!(
        read(json!({"based_on": "author"})),
        Ok(Some(author.clone()))
    );
    assert_eq!(read(json!({"based_on": null})), Ok(Some(None)));
    assert_eq!(read(json!({"name": "Staff"})), Ok(None));
    refused_alike("based_on", &[json!(7), json!(true), json!(["author"])]);
    let made = |v: Value| made(v).map(|n| (n.name, n.admin_access, n.based_on));
    let named = |on, base| Ok(("Staff".to_string(), on, base));
    let based = json!({"name": "Staff", "based_on": "author", "admin_access": false});
    assert_eq!(made(based), named(false, author));
    assert_eq!(
        made(json!({"name": "Staff", "based_on": null})),
        named(true, None)
    );
    let superuser = made(json!({"name": "Staff", "is_superuser": true}));
    assert!(matches!(superuser, Err(ApiError::Invalid(_))));
}

/// Issue #1461. Closest test: `the_base_is_a_text_or_null_or_left_alone` above; for these texts `null` is the same as leaving them out.
#[test]
fn the_words_are_texts_or_left_alone() {
    let read = |v: Value| role_patch(&v).map(|p| (p.name, p.description, p.key));
    let text = |t: &str| Some(t.to_string());
    let all = json!({"name": "Staff", "description": "The shop", "key": "staff"});
    let words = (text("Staff"), text("The shop"), text("staff"));
    assert_eq!(read(all.clone()), Ok(words));
    let null = json!({"name": null, "description": null, "key": null});
    assert_eq!(read(null.clone()), Ok((None, None, None)));
    assert_eq!(read(json!({})), Ok((None, None, None)));
    let made = |v: Value| made(v).map(|n| (n.name, n.description));
    assert_eq!(made(all), Ok(("Staff".into(), "The shop".into())));
    assert_eq!(made(null), Ok((String::new(), String::new())));
    for field in ["name", "description"] {
        refused_alike(
            field,
            &[json!(7), json!(false), json!(["Staff"]), json!({})],
        );
    }
    // Only a change takes a key.
    let refused = read(json!({"key": 7})).unwrap_err();
    assert_eq!(refused.field_errors()[0].field, "key");
}
