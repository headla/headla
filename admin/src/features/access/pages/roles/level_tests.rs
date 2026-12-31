//! The levels of a cell and what a side panel turns into when it is saved.

use super::super::scope::own_rule;
use super::*;
use serde_json::json;

/// A grant of `editor` on `articles`.
fn grant(privilege: &str, effect: &str, columns: Option<Vec<&str>>) -> Grant {
    super::super::support::grant("articles", privilege, effect, columns)
}

fn policy(id: i64, privilege: &str, using: Option<Value>, check: Option<Value>) -> Policy {
    Policy {
        id,
        role: "editor".into(),
        collection: "articles".into(),
        privilege: privilege.into(),
        name: "mine".into(),
        using,
        check,
    }
}

fn level(grants: &[Grant], policies: &[Policy], privilege: &str) -> Level {
    level_of(grants, policies, "editor", "articles", privilege)
}

#[test]
fn a_cell_is_no_all_some_or_blocked() {
    assert_eq!(level(&[], &[], "select"), Level::No);
    assert_eq!(
        level(&[grant("select", "allow", None)], &[], "select"),
        Level::All
    );
    assert_eq!(
        level(&[grant("select", "deny", None)], &[], "select"),
        Level::Blocked
    );
    assert_eq!(
        level(
            &[grant("select", "allow", Some(vec!["title"]))],
            &[],
            "select"
        ),
        Level::Some
    );
    let own = policy(1, "update", Some(own_rule("author")), None);
    assert_eq!(
        level(
            &[grant("update", "allow", None)],
            std::slice::from_ref(&own),
            "update"
        ),
        Level::Some
    );
    assert_eq!(
        level(&[grant("update", "allow", None)], &[own], "select"),
        Level::No
    );
}

#[test]
fn a_policy_that_says_nothing_does_not_limit() {
    let empty = policy(1, "select", Some(Value::Null), None);
    assert_eq!(
        level(&[grant("select", "allow", None)], &[empty], "select"),
        Level::All
    );
}

#[test]
fn a_level_has_its_own_key() {
    let keys: Vec<&str> = Level::ALL.iter().map(|l| l.key()).collect();
    assert_eq!(keys, vec!["no", "all", "some", "blocked"]);
}

#[test]
fn a_draft_starts_from_what_the_cell_says() {
    let grants = [grant("update", "allow", Some(vec!["title"]))];
    let policies = [policy(
        7,
        "update",
        Some(own_rule("author")),
        Some(json!({"status": {"_eq": "draft"}})),
    )];
    let d = draft_of(&grants, &policies, "editor", "articles", "update");
    assert_eq!(d.items, Scope::Own("author".into()));
    assert_eq!(d.fields, Some(vec!["title".to_string()]));
    assert!(matches!(d.save, Scope::Rule(_)));
    assert_eq!((d.policy, d.name.as_str()), (Some(7), "mine"));
    let none = draft_of(&[], &[], "editor", "articles", "select");
    assert_eq!(
        (none.items, none.fields, none.policy),
        (Scope::All, None, None)
    );
}

fn draft(privilege: &str) -> CellDraft {
    draft_of(&[], &[], "editor", "articles", privilege)
}

#[test]
fn saving_only_their_own_items_makes_an_allow_and_a_policy() {
    let mut d = draft("update");
    d.items = Scope::Own("author".into());
    let plan = plan("editor", &d).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        (plan.grant.effect.as_str(), plan.grant.columns),
        ("allow", None)
    );
    let PolicyChange::Create(body) = plan.policy else {
        panic!("no new policy")
    };
    assert_eq!(body.using, own_rule("author"));
    assert_eq!(body.check, Value::Null);
    assert_eq!(
        (body.role.as_str(), body.privilege.as_str()),
        ("editor", "update")
    );
}

#[test]
fn saving_what_may_be_saved_limits_an_add_by_its_check() {
    let mut d = draft("insert");
    d.items = Scope::Own("ignored".into());
    d.save = Scope::Custom(r#"{"status": {"_eq": "draft"}}"#.into());
    let PolicyChange::Create(body) = plan("editor", &d).unwrap_or_else(|e| panic!("{e}")).policy
    else {
        panic!("no policy")
    };
    assert_eq!(body.using, Value::Null, "an add has no item to look at yet");
    assert_eq!(body.check, json!({"status": {"_eq": "draft"}}));
}

#[test]
fn fields_are_kept_for_a_read_and_dropped_for_a_delete() {
    let mut d = draft("select");
    d.fields = Some(vec!["title".into()]);
    let p = plan("editor", &d).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.grant.columns, Some(vec!["title".to_string()]));
    let mut gone = draft("delete");
    gone.fields = Some(vec!["title".into()]);
    let p = plan("editor", &gone).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.grant.columns, None);
}

#[test]
fn an_empty_list_of_fields_is_refused() {
    let mut d = draft("select");
    d.fields = Some(vec![]);
    assert!(plan("editor", &d).is_err());
}

#[test]
fn a_policy_that_no_longer_limits_is_taken_away_and_a_changed_one_is_updated() {
    let policies = [policy(7, "update", Some(own_rule("author")), None)];
    let mut d = draft_of(
        &[grant("update", "allow", None)],
        &policies,
        "editor",
        "articles",
        "update",
    );
    d.items = Scope::All;
    assert_eq!(
        plan("editor", &d).map(|p| p.policy),
        Ok(PolicyChange::Remove(7))
    );
    d.items = Scope::Own("owner".into());
    assert!(matches!(
        plan("editor", &d).map(|p| p.policy),
        Ok(PolicyChange::Update(7, body)) if body.using == own_rule("owner") && body.name == "mine"
    ));
    assert_eq!(
        plan("editor", &draft("select")).map(|p| p.policy),
        Ok(PolicyChange::Keep)
    );
}

/// Issue #576: everyone who signs in holds the public role's grants, so its cells never offer Blocked; a deny stored on it before
/// is shown as it is, marked as no longer applying. Other roles keep all four choices, and a cell that nothing can limit has no Some.
#[test]
fn the_public_role_offers_no_blocked_and_marks_an_old_deny() {
    use headla_core::ANON_ROLE;
    assert_eq!(
        choices(true, ANON_ROLE),
        [Level::No, Level::All, Level::Some]
    );
    assert_eq!(choices(false, ANON_ROLE), [Level::No, Level::All]);
    assert_eq!(choices(true, "editor"), Level::ALL);
    assert_eq!(
        choices(false, "editor"),
        [Level::No, Level::All, Level::Blocked]
    );
    assert!(no_longer_applies(Level::Blocked, ANON_ROLE));
    assert!(!no_longer_applies(Level::Blocked, "editor"));
    assert!(!no_longer_applies(Level::All, ANON_ROLE));
}

/// Issue #572: an old deny on the public role is shown as No (the server ignores it); every other cell shows what it is. Extends
/// the #576 test above, which already sets up the public role and its old deny.
#[test]
fn an_old_public_deny_is_shown_as_no() {
    use headla_core::ANON_ROLE;
    assert_eq!(shown(Level::Blocked, ANON_ROLE), Level::No);
    assert_eq!(shown(Level::Blocked, "editor"), Level::Blocked);
    assert_eq!(shown(Level::All, ANON_ROLE), Level::All);
    assert_eq!(shown(Level::Some, ANON_ROLE), Level::Some);
}

// Closest test: `a_cell_is_no_all_some_or_blocked`, which sets its cases up with columns and policies; an allow that fills fields in is
// Some as well (issue #1311), and a deny never is.
#[test]
fn an_allow_that_fills_fields_in_is_some() {
    let mut filling = grant("insert", "allow", None);
    filling.presets = json!({"status": "draft"}).as_object().cloned();
    assert_eq!(level(&[filling.clone()], &[], "insert"), Level::Some);
    filling.effect = "deny".into();
    assert_eq!(level(&[filling], &[], "insert"), Level::Blocked);
}

// Issue #1328. Closest test: `a_cell_is_no_all_some_or_blocked`, which sets up one holder, `editor`; it cannot be extended, because this
// one needs two holders side by side (a role and an access policy) to show that a cell reads and writes the grants of the id it is asked
// about, which is how the Access table works on a policy.
#[test]
fn the_access_table_works_on_a_policy_id() {
    let id = "3f0c1d1e-5b0a-4c55-9a39-0d8a1f2b7c10";
    let mut of_policy = grant("select", "allow", None);
    of_policy.role = id.into();
    let mut denied = grant("delete", "deny", None);
    denied.role = id.into();
    let grants = [of_policy, denied, grant("update", "allow", None)];
    let at = |privilege: &str| level_of(&grants, &[], id, "articles", privilege);
    assert_eq!(at("select"), Level::All);
    assert_eq!(at("delete"), Level::Blocked, "a policy may hold a deny");
    assert_eq!(
        at("update"),
        Level::No,
        "the grant of a role is not the policy's"
    );
    assert_eq!(choices(true, id), Level::ALL);
    let mut d = draft_of(&grants, &[], id, "articles", "update");
    d.items = Scope::Own("author".into());
    let plan = plan(id, &d).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(plan.grant.role, id, "a save writes the grant of the policy");
    let PolicyChange::Create(body) = plan.policy else {
        panic!("no new row policy")
    };
    assert_eq!(body.role, id);
}

// No closest test: `preset::refused` is tested with plain texts in `preset_tests.rs`; this asks which refusals of a draft go to a row.
#[test]
fn a_refusal_that_says_what_was_saved_is_not_put_under_a_row() {
    let mut d = draft("update");
    d.presets = vec![Preset::new("status", preset::Fill::Person)];
    assert_eq!(d.refused_row(), None, "nothing was refused");
    d.error = Refusal::of(
        Step::Grant,
        "\"status\" does not take this value.".to_string(),
    );
    assert_eq!(d.refused_row(), Some("status"));
    // With a title ("Only the rule was saved") the panel shows it whole: a row would leave the title out.
    d.error.title = "Only the rule was saved".into();
    assert_eq!(d.refused_row(), None);
}

// Closest test: `a_refusal_that_says_what_was_saved_is_not_put_under_a_row`; that one is about the title, these about the step and Done.
#[test]
fn only_a_refusal_of_the_grant_is_put_under_a_row() {
    let mut d = draft("update");
    d.presets = vec![Preset::new("status", preset::Fill::Person)];
    let said = "Value for field \"status\" is not allowed in this rule.".to_string();
    d.error = Refusal::of(Step::Policy, said.clone());
    assert_eq!(
        d.refused_row(),
        None,
        "a refused row policy that names status"
    );
    d.error = Refusal::of(Step::Grant, said);
    assert_eq!(d.refused_row(), Some("status"));
}

#[test]
fn done_with_invalid_json_in_a_row_says_so_and_not_that_a_value_is_missing() {
    let mut d = draft("update");
    d.presets = vec![Preset::new("meta", preset::Fill::Text("{\"a\":".into()))];
    let said = plan("editor", &d).unwrap_err();
    assert!(said.starts_with("meta isn't valid JSON: "), "{said}");
    d.presets = vec![Preset::new("meta", preset::Fill::Empty)];
    assert_eq!(
        plan("editor", &d).unwrap_err(),
        t!("access-fill-in-unfinished")
    );
}
