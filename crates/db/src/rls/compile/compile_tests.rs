//! Row-policy compilation: allow, deny, USING / CHECK per command, bad rules skipped.

use super::*;
use serde_json::json;

fn grant(role: &str, privilege: &str, effect: &str) -> Grant {
    Grant {
        id: 0,
        role_id: role.into(),
        collection: "articles".into(),
        privilege: privilege.into(),
        effect: effect.into(),
        columns: None,
        presets: None,
    }
}

fn rule(role: &str, privilege: &str, using: Option<Value>, check: Option<Value>) -> RowPolicy {
    RowPolicy {
        id: 0,
        role_id: role.into(),
        collection: "articles".into(),
        privilege: privilege.into(),
        name: "rule".into(),
        using_expr: using,
        check_expr: check,
    }
}

fn snap(grants: Vec<Grant>, row_policies: Vec<RowPolicy>) -> Snapshot {
    Snapshot {
        collections: vec![Collection {
            collection: "articles".into(),
            fields: vec![
                Field::primary_key(),
                Field::new("status", FieldType::String),
            ],
            ..Default::default()
        }],
        grants,
        row_policies,
        ..Default::default()
    }
}

#[test]
fn allow_with_using_becomes_a_permissive_select_policy() {
    let s = snap(
        vec![grant("anon", "select", "allow")],
        vec![rule(
            "anon",
            "select",
            Some(json!({"status": {"_eq": "published"}})),
            None,
        )],
    );
    let (st, problems) = policy_statements(&s, "articles");
    assert!(problems.is_empty());
    assert_eq!(
        st,
        vec!["CREATE POLICY \"hp_select_1_0\" ON \"articles\" AS PERMISSIVE FOR SELECT TO \"headla_anon\", \"headla_authenticated\" USING (('anon' = ANY (auth.read_roles())) AND \"articles\".\"status\" = 'published')"]
    );
}

/// Issue #576: a deny on the public role, stored before the rule, no longer applies: it would shut out everyone who signs in,
/// since they all hold the public grants. Its allow on the same command still compiles.
#[test]
fn a_public_deny_is_not_compiled() {
    let s = snap(
        vec![
            grant(ANON_ROLE, "delete", "deny"),
            grant(ANON_ROLE, "select", "allow"),
            grant(ANON_ROLE, "insert", "allow"),
            // Issue #799: only a grant that `Grant::allows` or `Grant::denies` reaches the database, the rule the row
            // policies in force follow too; an effect that is neither compiles to nothing.
            grant("editor", "update", "maybe"),
        ],
        vec![],
    );
    let (st, problems) = policy_statements(&s, "articles");
    assert!(problems.is_empty());
    assert_eq!(st.len(), 2, "{st:?}");
    assert!(st[0].contains("AS PERMISSIVE FOR SELECT"), "{}", st[0]);
    // Issue #744: every caller holds the public read grants (`auth.read_roles()`), only the public its other grants.
    assert!(st[0].contains("= ANY (auth.read_roles())"), "{}", st[0]);
    assert!(
        st[1].contains("FOR INSERT") && st[1].contains("= ANY (auth.roles())"),
        "{}",
        st[1]
    );
}

#[test]
fn deny_is_restrictive_and_quotes_are_escaped() {
    let s = snap(vec![grant("guest's", "delete", "deny")], vec![]);
    let (st, _) = policy_statements(&s, "articles");
    assert_eq!(st.len(), 1);
    assert!(
        st[0]
            .starts_with("CREATE POLICY \"hd_delete_1\" ON \"articles\" AS RESTRICTIVE FOR DELETE"),
        "{}",
        st[0]
    );
    assert!(st[0].contains("USING (NOT"), "{}", st[0]);
    assert!(st[0].contains("E'guest\\'s'"), "{}", st[0]);
    assert!(!st[0].contains("WITH CHECK"), "{}", st[0]);
}

#[test]
fn update_falls_back_to_using_insert_does_not() {
    let own = json!({"status": {"_eq": "draft"}});
    let s = snap(
        vec![
            grant("author", "insert", "allow"),
            grant("author", "update", "allow"),
        ],
        vec![
            rule("author", "insert", Some(own.clone()), None),
            rule("author", "update", Some(own), None),
        ],
    );
    let (st, _) = policy_statements(&s, "articles");
    assert_eq!(st.len(), 2);
    assert!(st[0].ends_with("FOR INSERT TO \"headla_anon\", \"headla_authenticated\" WITH CHECK ('author' = ANY (auth.roles()))"), "{}", st[0]);
    assert!(
        st[1].contains(
            "USING (('author' = ANY (auth.roles())) AND \"articles\".\"status\" = 'draft')"
        ),
        "{}",
        st[1]
    );
    assert!(
        st[1].contains(
            "WITH CHECK (('author' = ANY (auth.roles())) AND \"articles\".\"status\" = 'draft')"
        ),
        "{}",
        st[1]
    );
}

#[test]
fn rules_that_do_not_compile_are_skipped_and_reported() {
    let s = snap(
        vec![grant("anon", "select", "allow")],
        vec![rule(
            "anon",
            "select",
            Some(json!({"missing": {"_eq": 1}})),
            None,
        )],
    );
    let (st, problems) = policy_statements(&s, "articles");
    assert!(st.is_empty());
    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with("articles/rule:"), "{}", problems[0]);
}
