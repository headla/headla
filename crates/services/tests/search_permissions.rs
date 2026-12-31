//! What a caller cannot read, a search never matches through (issue #105): a column without a grant, and the title of a related item of a
//! collection without a grant.

mod search_helpers;

use headla_core::{Caller, Key, Query};
use headla_services::CollectionPatch;
use headla_testkit::{with_env, Env, ADMIN_PW};
use search_helpers::{docs_as_admin, found, reader_with};
use serde_json::json;

/// The administrator after making `docs`, and a reader who may read only the id and title of `docs`.
async fn title_reader(env: &Env) -> (Caller, Caller) {
    let admin = docs_as_admin(env).await;
    let titles = Some(vec!["id".to_string(), "title".to_string()]);
    let (_, reader) = reader_with(env, &admin, &[("docs", titles)]).await;
    (admin, reader)
}

#[tokio::test]
async fn a_caller_never_matches_through_a_column_they_may_not_read() {
    with_env(true, |env| async move {
        let (_, reader) = title_reader(&env).await;
        let none = Vec::<i64>::new();
        assert_eq!(
            found(&env, &reader, "docs", "headless").await,
            [1, 2],
            "a column they may read"
        );
        assert_eq!(
            found(&env, &reader, "docs", "plain").await,
            none,
            "a column they may not read matches nothing"
        );
        assert_eq!(
            found(&env, &reader, "docs", "42").await,
            none,
            "not the number column, not the text that has it"
        );
        assert_eq!(found(&env, &reader, "docs", "2026-11-29").await, none);
    })
    .await;
}

// Closest test: `a_caller_never_matches_through_a_column_they_may_not_read` above, which sets up the same reader; with this case
// (issue #293) it ran over the 50-line limit, so the stem of a long text has a test of its own.
#[tokio::test]
async fn a_caller_never_matches_through_the_stem_of_a_long_text_they_may_not_read() {
    with_env(true, |env| async move {
        let (admin, reader) = title_reader(&env).await;
        let none = Vec::<i64>::new();
        // In English "running" finds the note "We run" by its stem alone, through the `tsvector` of `note`, for a caller who may read
        // the note and never for one who may not.
        let english = CollectionPatch {
            search_language: Some("english".into()),
            ..Default::default()
        };
        env.services
            .schema
            .update_collection("docs", &english, &admin)
            .await
            .unwrap();
        let row = json!({"title": "Morning", "note": "We run at dawn"});
        env.services
            .items
            .create("docs", &row, &admin)
            .await
            .unwrap();
        assert_eq!(
            found(&env, &admin, "docs", "running").await,
            [5],
            "the stem of the note"
        );
        assert_eq!(
            found(&env, &reader, "docs", "running").await,
            none,
            "not through a note they may not read"
        );
        assert_eq!(
            found(&env, &reader, "docs", "morning").await,
            [5],
            "the title they may read still is"
        );
    })
    .await;
}

/// The author of article 1 as the administrator reads it, and a search term for each of its texts: (name, email) quoted.
async fn first_author(env: &Env, admin: &Caller) -> (String, String) {
    let author = env
        .services
        .items
        .get("authors", Key::Number(1), &Query::default(), admin)
        .await
        .unwrap();
    let quoted = |key: &str| format!("\"{}\"", author[key].as_str().unwrap_or("x"));
    (quoted("name"), quoted("email"))
}

#[tokio::test]
async fn a_caller_never_matches_through_the_title_of_a_related_item_they_may_not_read() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let (id, reader) = reader_with(&env, &admin, &[("articles", None)]).await;
        let (name, _) = first_author(&env, &admin).await;
        let by_name = found(&env, &admin, "articles", &name).await;
        assert!(
            !by_name.is_empty(),
            "the administrator finds articles by the name of their author"
        );
        assert_eq!(
            found(&env, &reader, "articles", &name).await,
            Vec::<i64>::new(),
            "no right to read the authors"
        );
        env.services
            .roles
            .set_grant(&id, "authors", "select", Some("allow"), None, &admin)
            .await
            .unwrap();
        assert_eq!(
            found(&env, &reader, "articles", &name).await,
            by_name,
            "with the right to read them, the same articles"
        );
    })
    .await;
}

// Closest test: `a_caller_never_matches_through_the_title_of_a_related_item_they_may_not_read` above; with this case it ran over the 50-line
// limit for a function, so the column grant on the authors is its own test.
#[tokio::test]
async fn a_caller_who_may_not_read_the_title_column_never_matches_through_another_column_of_the_related_item(
) {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let no_name = Some(vec!["id".to_string(), "email".to_string()]);
        let grants = [("articles", None), ("authors", no_name)];
        let (_, reader) = reader_with(&env, &admin, &grants).await;
        let (name, email) = first_author(&env, &admin).await;
        assert!(
            !found(&env, &admin, "articles", &name).await.is_empty(),
            "the administrator finds articles by the name of their author"
        );
        // The search does not fall back to another column the caller may read (the email) in place of the title.
        assert_eq!(
            found(&env, &reader, "articles", &email).await,
            Vec::<i64>::new(),
            "the name may not be read, so no link is searched"
        );
        assert_eq!(
            found(&env, &reader, "articles", &name).await,
            Vec::<i64>::new()
        );
    })
    .await;
}
