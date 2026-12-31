//! The variables of a rule or filter (`{"_fn": "auth.uid"}`): the SQL of each, recorded before the variables became a registry
//! (issue #1094), and what is refused.
//!
//! The closest tests are `relations_and_functions` in `src/query/query_tests.rs` (one variable in one filter; its file is at the
//! size limit) and the recorded copy of `operator_sql.rs` (`auth.roles` under every operator). Neither compiles a row rule.

use headla_core::*;
use headla_db::query::condition_sql;
use headla_db::rls::policy_statements;
use serde_json::{json, Value};

#[path = "common/articles.rs"]
mod articles;
#[path = "rule_variables/casts.rs"]
mod casts;
mod common;
#[path = "rule_variables/examples.rs"]
mod examples;
#[path = "rule_variables/ids.rs"]
mod ids;
#[path = "rule_variables/now.rs"]
mod now;
#[path = "rule_variables/person.rs"]
mod person;
#[path = "rule_variables/today.rs"]
mod today;
#[path = "rule_variables/true_or_false.rs"]
mod true_or_false;

/// The fields of the articles, one of each type of column, and the PostgreSQL type of each.
const COLUMNS: [(&str, FieldType, &str); 7] = [
    ("status", FieldType::String, "text"),
    ("seen", FieldType::DateTime, "timestamptz"),
    ("tags", FieldType::Json, "jsonb"),
    ("views", FieldType::Integer, "bigint"),
    ("price", FieldType::Float, "numeric"),
    ("live", FieldType::Boolean, "boolean"),
    ("code", FieldType::Uuid, "uuid"),
];

/// Articles with a field of each type of [`COLUMNS`], and one read rule for the role `writer`.
fn snapshot(rule: Value) -> Snapshot {
    let fields = COLUMNS.map(|(name, kind, _)| Field::new(name, kind));
    let mut snap = articles::articles([fields.to_vec(), ids::links()].concat());
    snap.grants = vec![Grant {
        id: 1,
        role_id: "writer".into(),
        collection: "articles".into(),
        privilege: "select".into(),
        effect: "allow".into(),
        columns: None,
        presets: None,
    }];
    snap.row_policies = vec![RowPolicy {
        id: 1,
        role_id: "writer".into(),
        collection: "articles".into(),
        privilege: "select".into(),
        name: "rule".into(),
        using_expr: Some(rule),
        check_expr: None,
    }];
    snap
}

/// The SQL of `filter` on articles, as a list filter.
fn filtered(filter: &Value) -> ApiResult<String> {
    condition_sql(&snapshot(json!({})), "articles", filter)
}

/// Why `filter` is refused (it has to be).
fn refusal(filter: &Value) -> String {
    match filtered(filter) {
        Err(ApiError::InvalidQuery(why)) => why.to_string(),
        other => panic!("{filter}: {other:?}"),
    }
}

/// Holds that `rule` compiles to `filter` as a list filter, and to a database policy with `condition`.
fn compiles_to(rule: &Value, filter: &str, condition: &str) {
    assert_eq!(filtered(rule).ok().as_deref(), Some(filter), "{rule}");
    assert_policy(rule, condition);
}

/// `rule` as a row rule becomes one database policy with `condition` beside the role check.
fn assert_policy(rule: &Value, condition: &str) {
    let (policies, problems) = policy_statements(&snapshot(rule.clone()), "articles");
    assert_eq!(problems, Vec::<String>::new(), "{rule}");
    let policy = format!(
        "CREATE POLICY \"hp_select_1_0\" ON \"articles\" AS PERMISSIVE FOR SELECT TO \"headla_anon\", \
         \"headla_authenticated\" USING (('writer' = ANY (auth.read_roles())) AND {condition})"
    );
    assert_eq!(policies, [policy], "{rule}");
}

/// Each variable in a rule: the SQL of the rule as a list filter, and as the condition of the database policy.
#[test]
fn the_four_variables_compile_to_the_same_sql_as_before() {
    let cases = [
        (
            json!({"code": {"_eq": {"_fn": "auth.uid"}}}),
            r#""articles"."code" = CAST((auth.uid()) AS uuid)"#,
            r#""articles"."code" = CAST((auth.uid()) AS uuid)"#,
        ),
        (
            json!({"status": {"_eq": {"_fn": "auth.role"}}}),
            r#""articles"."status" = CAST((auth.role()) AS text)"#,
            r#""articles"."status" = CAST((auth.role()) AS text)"#,
        ),
        (
            json!({"status": {"_in": {"_fn": "auth.roles"}}}),
            r#""articles"."status"::text = ANY(auth.roles())"#,
            r#"("articles"."status"::text = ANY(auth.roles()))"#,
        ),
        (
            json!({"seen": {"_lte": {"_fn": "now"}}}),
            r#""articles"."seen" <= CAST((now()) AS timestamptz)"#,
            r#""articles"."seen" <= CAST((now()) AS timestamptz)"#,
        ),
    ];
    for (rule, filter, condition) in cases {
        compiles_to(&rule, filter, condition);
    }
}

#[test]
fn auth_roles_still_works_with_in() {
    let roles = json!({"_fn": "auth.roles"});
    assert_eq!(
        filtered(&json!({"status": {"_not_in": roles}}))
            .ok()
            .as_deref(),
        Some(
            r#""articles"."status" IS NULL OR (NOT ("articles"."status"::text = ANY(auth.roles())))"#
        )
    );
    // A list is no single value, so any other operator refuses it, and so does a list of values that holds it.
    for right in [
        json!({"_eq": roles}),
        json!({"_in": ["a", roles]}),
        json!({"_not_in": [roles]}),
        json!({"_contains": roles}),
        json!({"_neq_any_case": roles}),
    ] {
        assert_eq!(
            refusal(&json!({"status": right})),
            "auth.roles() is a list; use it with _in or _not_in.",
            "{right}"
        );
    }
}

/// The closest test is `auth_roles_still_works_with_in`; it reads the variable that is a list, whose SQL takes another path
/// than a variable that is one value (issue #1134).
#[test]
fn a_variable_of_one_value_works_in_a_list_and_in_the_text_operators() {
    let role = json!({"_fn": "auth.role"});
    let cases = [
        (
            json!({"_in": role}),
            r#""articles"."status" IN (CAST((auth.role()) AS text))"#,
        ),
        (
            json!({"_not_in": ["a", role]}),
            r#""articles"."status" IS NULL OR (NOT "articles"."status" IN ('a', CAST((auth.role()) AS text)))"#,
        ),
        (
            json!({"_eq_any_case": role}),
            r#"lower("articles"."status"::text) = lower(CAST((auth.role()) AS text))"#,
        ),
        (
            json!({"_not_contains": role}),
            r#""articles"."status" IS NULL OR (NOT (strpos("articles"."status"::text, CAST((auth.role()) AS text)) > 0))"#,
        ),
    ];
    for (right, sql) in cases {
        let filter = json!({"status": right});
        assert_eq!(filtered(&filter).ok().as_deref(), Some(sql), "{filter}");
    }
}

const UNKNOWN: &str =
    "Unknown function; use auth.uid, auth.person, auth.role, auth.roles, now or today.";

/// `call` is refused with `why` on `field` under `operator` and, on the text field `status` and the JSON field
/// `tags`, under every operator that compares with a value, and as an element of the list of `_in` and `_not_in` (issue #1134:
/// there and under the text operators it was bound as its JSON text, so a negated rule let every row through). The four operators
/// that take true or false refuse it with their own message (issue #1184). A row rule that names it makes no policy.
fn assert_refused_everywhere(field: &str, operator: &str, call: &Value, why: &str) {
    let mut filters = vec![(json!({field: {operator: call}}), why.to_string())];
    for field in ["status", "tags"] {
        for operator in items::operators::shared().ids() {
            let why = if true_or_false::OPERATORS.contains(&operator) {
                true_or_false::refused_by(operator)
            } else {
                why.to_string()
            };
            let rights = match operator {
                "_between" | "_not_between" => vec![json!([call, call])],
                "_in" | "_not_in" => vec![call.clone(), json!(["a", call])],
                _ => vec![call.clone()],
            };
            filters.extend(
                rights
                    .iter()
                    .map(|right| (json!({field: {operator: right}}), why.clone())),
            );
        }
    }
    assert!(filters.len() > 40, "every operator: {}", filters.len());
    for (filter, why) in filters {
        assert_refused(&filter, &why);
    }
}

/// `filter` is refused with `why` in a list, and as a row rule it makes no policy and is reported as a problem.
fn assert_refused(filter: &Value, why: &str) {
    assert_eq!(refusal(filter), why, "{filter}");
    let (policies, problems) = policy_statements(&snapshot(filter.clone()), "articles");
    assert_eq!(policies, Vec::<String>::new(), "{filter}");
    assert_eq!(problems.len(), 1, "{filter}");
}

#[test]
fn an_unknown_variable_is_refused_and_the_error_lists_the_known_ones() {
    for call in [
        json!({"_fn": "pg_sleep"}),
        json!({"_fn": "auth.uid()"}),
        json!({"_fn": 1}),
        json!({"_fn": null}),
    ] {
        assert_refused_everywhere("status", "_eq", &call, UNKNOWN);
    }
}

#[test]
fn a_variable_object_with_an_undeclared_key_is_refused() {
    // The function is known, so the message says what is wrong with its keys (issue #1166).
    for (id, takes) in [
        ("auth.uid", "no other key"),
        ("auth.role", "no other key"),
        ("auth.roles", "no other key"),
        ("now", now::TAKES),
        ("today", today::TAKES),
    ] {
        let why = format!("{id} takes {takes}.");
        assert_refused_everywhere("seen", "_lt", &json!({"_fn": id, "x": 1}), &why);
    }
}

/// The closest test is `an_unknown_variable_is_refused_and_the_error_lists_the_known_ones`; there the variable itself is wrong, and
/// here a known one meets a column its value has no cast to, which PostgreSQL refused only when the query or the policy ran.
#[test]
fn a_variable_is_refused_on_a_column_its_value_has_no_cast_to() {
    let now = json!({"_fn": "now"});
    for field in ["id", "views", "tags"] {
        let why = format!("now() can't be compared with the values of \"{field}\".");
        for right in [
            json!({"_eq": now}),
            json!({"_in": now}),
            json!({"_not_in": now}),
            json!({"_in": [null, now]}),
            json!({"_not_in": [null, now]}),
        ] {
            assert_refused(&json!({field: right}), &why);
        }
    }
}

/// The closest test is `a_variable_is_refused_on_a_column_its_value_has_no_cast_to`; it holds the refusals, and this one asks
/// PostgreSQL about each variable and type of column, so a filter is refused exactly when the database has no such cast. The id of a
/// person and the word of `auth.role` are refused on more: PostgreSQL casts text to every type, and fails on each value (issue #1288).
#[tokio::test]
async fn a_variable_is_taken_exactly_where_postgresql_can_cast_it() {
    let wrong = casts::in_a_schema_of_its_own("rule_variables").await;
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The closest test is `a_variable_is_taken_exactly_where_postgresql_can_cast_it`: it runs the check once; this one runs it twice with
/// a changed first migration between the runs, as after a change of `migrations/0001`. A schema left by the first run would be
/// refused with `VersionMismatch(1)` (issue #1265), so none may stay, which `drop_schema` (it ignores its errors) never says itself.
/// A schema that is still there is looked for first: under another name than its own none would ever be found (issue #1791).
#[tokio::test]
async fn the_cast_check_leaves_no_schema_and_runs_again_after_a_changed_migration() {
    let name = "rule_variables_twice";
    let db = common::fresh(name).await;
    let there = casts::schemas_left(name).await;
    db.drop_schema().await;
    assert_eq!(there, Vec::from_iter(db.pg_schema));
    let first = casts::in_a_schema_of_its_own(name).await;
    casts::change_first_migration(name).await;
    let second = casts::in_a_schema_of_its_own(name).await;
    assert_eq!((first, second), (vec![], vec![]));
    assert_eq!(casts::schemas_left(name).await, Vec::<String>::new());
}
