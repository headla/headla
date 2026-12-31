//! The rule variable `now` with an offset (issue #1136) against PostgreSQL: a rule about the last seven days.
//!
//! The closest tests are `check_expressions_block_foreign_rows` in `rls.rs` (a rule on a fixed value) and
//! `direct_sql_sees_only_rows_from_today_on` in `today.rs`, whose file has no room left and whose edge is a midnight. Neither has a
//! rule whose edge is a length of time before the request.

use super::{collection_of, count_as, insert_as};
use headla_core::{ApiError, Caller, Field, FieldType, Query};
use headla_testkit::{with_env, Env, AUTHOR_PW};
use serde_json::{json, Value};

const NOTES: &str = "SELECT count(*) FROM notes";

/// What a rule or filter says: made at most as long ago as `offset`.
fn made_since(offset: &str) -> Value {
    json!({"made": {"_gte": {"_fn": "now", "offset": offset}}})
}

/// A row rule for the author role on notes; `part` is `using` or `check`.
fn rule_of(privilege: &str, part: &str, offset: &str) -> Value {
    json!({"role": "author", "collection": "notes", "privilege": privilege, "name": "recent", part: made_since(offset)})
}

/// Notes made six days, eight days and one hour ago, and a caller of the author role, which may read and add notes.
async fn notes(env: &Env) -> Caller {
    let sys = Caller::system(None);
    let mut new = collection_of("notes", "number", "title", false);
    new.fields.push(Field::new("made", FieldType::DateTime));
    let schema = &env.services.schema;
    schema.create_collection(new, &sys).await.unwrap();
    for privilege in ["select", "insert"] {
        let roles = &env.services.roles;
        let grant = roles.set_grant("author", "notes", privilege, Some("allow"), None, &sys);
        grant.await.unwrap();
    }
    sqlx::query(
        "INSERT INTO notes (title, made) VALUES ('six days', now() - interval '6 days'),
         ('eight days', now() - interval '8 days'), ('one hour', now() - interval '1 hour')",
    )
    .execute(&env.db.pool)
    .await
    .unwrap();
    env.caller("author@example.com", AUTHOR_PW).await.unwrap()
}

async fn save(env: &Env, rule: &Value) -> Result<i64, ApiError> {
    let sys = Caller::system(None);
    env.services.roles.save_row_policy(None, rule, &sys).await
}

/// The titles `caller` gets from the list of notes with `filter`, in order.
async fn listed(env: &Env, caller: &Caller, filter: Option<Value>) -> Vec<String> {
    let query = Query {
        filter,
        ..Default::default()
    };
    let (rows, _) = env
        .services
        .items
        .list("notes", &query, caller)
        .await
        .unwrap();
    let rows = rows.as_array().unwrap().iter();
    let mut titles: Vec<String> = rows
        .map(|row| row["title"].as_str().unwrap().to_string())
        .collect();
    titles.sort();
    titles
}

#[tokio::test]
async fn direct_sql_sees_only_rows_newer_than_seven_days() {
    with_env(true, |env| async move {
        let author = notes(&env).await;
        save(&env, &rule_of("select", "using", "-7d"))
            .await
            .unwrap();
        assert_eq!(count_as(&env, &author, NOTES).await, Ok(2));
        let old = "SELECT count(*) FROM notes WHERE title = 'eight days'";
        assert_eq!(count_as(&env, &author, old).await, Ok(0));
        let all = count_as(&env, &Caller::system(None), NOTES).await;
        assert_eq!(all, Ok(3), "the row of eight days ago is there");
    })
    .await;
}

#[tokio::test]
async fn a_check_rule_with_an_offset_refuses_an_old_row() {
    with_env(true, |env| async move {
        let author = notes(&env).await;
        save(&env, &rule_of("insert", "check", "-7d"))
            .await
            .unwrap();
        let old = "INSERT INTO notes (title, made) VALUES ('old', now() - interval '8 days')";
        let refused = insert_as(&env, &author, old).await;
        assert!(refused.unwrap_err().contains("row-level security"));
        let recent = "INSERT INTO notes (title, made) VALUES ('new', now() - interval '6 days')";
        assert_eq!(insert_as(&env, &author, recent).await, Ok(1));
    })
    .await;
}

#[tokio::test]
async fn a_list_filter_with_an_offset_gives_the_same_rows_as_the_rule() {
    with_env(true, |env| async move {
        let author = notes(&env).await;
        let sys = Caller::system(None);
        for (offset, titles) in [
            ("-7d", vec!["one hour", "six days"]),
            ("-2h", vec!["one hour"]),
            ("-30m", vec![]),
            ("-99999d", vec!["eight days", "one hour", "six days"]),
        ] {
            let filtered = listed(&env, &sys, Some(made_since(offset))).await;
            assert_eq!(filtered, titles, "the filter, {offset}");
            let rule = save(&env, &rule_of("select", "using", offset))
                .await
                .unwrap();
            let ruled = listed(&env, &author, None).await;
            assert_eq!(ruled, titles, "the rule, {offset}");
            let roles = &env.services.roles;
            roles.delete_row_policy(rule, &sys).await.unwrap();
        }
    })
    .await;
}

#[tokio::test]
async fn saving_a_row_rule_with_a_bad_offset_is_refused() {
    with_env(true, |env| async move {
        notes(&env).await;
        let sys = Caller::system(None);
        let roles = &env.services.roles;
        let before = roles.row_policies(&sys).await.unwrap().len();
        for (privilege, part) in [("select", "using"), ("insert", "check")] {
            let refused = save(&env, &rule_of(privilege, part, "-7w")).await;
            assert!(
                matches!(&refused, Err(ApiError::InvalidPayload(_))),
                "{part}: {refused:?}"
            );
        }
        let after = roles.row_policies(&sys).await.unwrap().len();
        assert_eq!(after, before, "nothing was saved");
    })
    .await;
}
