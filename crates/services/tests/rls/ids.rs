//! `auth.uid` and `auth.role` in a row rule, on each type of field, against PostgreSQL (issue #1288): a pair that fits reads the rows
//! it names, any other is refused when the rule is saved, and one that is stored all the same lets no row through.
//!
//! The closest tests are `a_person_sees_only_rows_with_their_email` in `rls.rs` (a text field; the file has no room left) and
//! `direct_sql_sees_only_rows_newer_than_seven_days` in `now_offset.rs`. Neither has a UUID field or a link.

use super::{collection_of, count_as};
use headla_core::demo::AUTHOR_ROLE_ID;
use headla_core::{ApiError, Caller, Field, FieldType, Query};
use headla_testkit::{with_env, Env, AUTHOR_PW};
use serde_json::{json, Value};

const PAPERS: &str = "SELECT count(*) FROM papers";

/// Two papers, one about the author (`owner`, `owner_text`, `profile`) and the word a signed-in person has as `auth.role`, and one
/// about somebody else; both have the first of the demo's authors, who have number keys. The caller may read papers by a rule.
async fn papers(env: &Env) -> Caller {
    let sys = Caller::system(None);
    let schema = &env.services.schema;
    let profiles = collection_of("profiles", "uuid7", "name", false);
    schema.create_collection(profiles, &sys).await.unwrap();
    let mut new = collection_of("papers", "number", "word", false);
    new.fields.push(Field::new("owner_text", FieldType::String));
    new.fields.push(Field::new("owner", FieldType::Uuid));
    for (name, target) in [("profile", "profiles"), ("writer", "authors")] {
        let mut link = Field::new(name, FieldType::M2o);
        link.related_collection = Some(target.into());
        new.fields.push(link);
    }
    schema.create_collection(new, &sys).await.unwrap();
    let roles = &env.services.roles;
    let grant = roles.set_grant("author", "papers", "select", Some("allow"), None, &sys);
    grant.await.unwrap();
    let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
    let other = "018f0000-0000-7000-8000-0000000005f6";
    for (id, word) in [
        (author.user.as_deref().unwrap(), "authenticated"),
        (other, "anon"),
    ] {
        sqlx::query("INSERT INTO profiles (id, name) VALUES ($1::uuid, $2)")
            .bind(id)
            .bind(word)
            .execute(&env.db.pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO papers (word, owner_text, owner, profile, writer) VALUES ($2, $1, $1::uuid, $1::uuid, 1)",
        )
        .bind(id)
        .bind(word)
        .execute(&env.db.pool)
        .await
        .unwrap();
    }
    author
}

/// The filter that compares `field` with the variable `id`.
fn compares(field: &str, op: &str, id: &str) -> Value {
    json!({field: {op: {"_fn": id}}})
}

async fn save(env: &Env, rule: &Value) -> Result<i64, ApiError> {
    let body = json!({"role": "author", "collection": "papers", "privilege": "select", "name": "mine", "using": rule});
    let sys = Caller::system(None);
    env.services.roles.save_row_policy(None, &body, &sys).await
}

/// How many papers the list of the item service gives `caller`, after the same count by direct SQL.
async fn seen(env: &Env, caller: &Caller) -> usize {
    let counted = count_as(env, caller, PAPERS).await.unwrap();
    let items = &env.services.items;
    let (rows, _) = items
        .list("papers", &Query::default(), caller)
        .await
        .unwrap();
    let listed = rows.as_array().unwrap().len();
    assert_eq!(counted, listed as i64, "direct SQL and the list");
    listed
}

#[tokio::test]
async fn a_rule_with_a_variable_that_fits_its_field_reads_the_rows_it_names() {
    with_env(true, |env| async move {
        let author = papers(&env).await;
        let token = Caller {
            token: Some("t1".into()),
            token_person: author.user.clone(),
            user: None,
            roles: vec![AUTHOR_ROLE_ID.into()],
            ..author.clone()
        };
        // An API token is no person: it has no id, and its word is `anon`, that of the other paper.
        for (field, id, by_token) in [
            ("owner_text", "auth.uid", 0),
            ("owner", "auth.uid", 0),
            ("profile", "auth.uid", 0),
            ("word", "auth.role", 1),
        ] {
            let rule = save(&env, &compares(field, "_eq", id)).await.unwrap();
            assert_eq!(seen(&env, &author).await, 1, "{id} on {field}");
            assert_eq!(seen(&env, &token).await, by_token, "{id} on {field}");
            let sys = Caller::system(None);
            let roles = &env.services.roles;
            roles.delete_row_policy(rule, &sys).await.unwrap();
        }
    })
    .await;
}

#[tokio::test]
async fn a_rule_with_a_variable_that_does_not_fit_is_refused_and_a_stored_one_shows_no_row() {
    with_env(true, |env| async move {
        let author = papers(&env).await;
        let fits = save(&env, &compares("owner", "_eq", "auth.uid"))
            .await
            .unwrap();
        for (field, id) in [
            ("writer", "auth.uid"),
            ("writer", "auth.role"),
            ("owner", "auth.role"),
            ("profile", "auth.role"),
        ] {
            let why = format!("{id}() can't be compared with the values of \"{field}\".");
            for op in ["_eq", "_neq"] {
                let rule = compares(field, op, id);
                let refused = save(&env, &rule).await;
                assert!(
                    matches!(&refused, Err(ApiError::InvalidPayload(e)) if e.to_string().contains(&why)),
                    "{rule}: {refused:?}"
                );
                // Stored before such a pair was refused: the start of the server names the rule, the field and the variable, and no
                // read fails or shows a row.
                sqlx::query("UPDATE headla_row_policies SET using_expr = $2 WHERE id = $1")
                    .bind(fits)
                    .bind(&rule)
                    .execute(&env.db.pool)
                    .await
                    .unwrap();
                env.services.ctx.written().await;
                let skipped = env.services.sync_policies().await.unwrap();
                assert_eq!(skipped.len(), 1, "{skipped:?}");
                assert!(skipped[0].starts_with("papers/mine: "), "{skipped:?}");
                assert!(skipped[0].contains(&why), "{skipped:?}");
                assert_eq!(seen(&env, &author).await, 0, "{rule}");
            }
        }
    })
    .await;
}
