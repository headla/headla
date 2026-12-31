//! The calls the steps make (`target_calls.rs`): the request with its JSON body, and the clean-up frames, which leave nothing
//! behind whatever the step returned. A new test file: `target.rs` had no tests, and the closest (`batch_tests.rs`) checks the
//! screenshot batches, not the calls they make.

use super::calls::refused;
use super::*;

#[test]
fn a_null_body_sends_no_body_and_any_other_value_is_sent() {
    let none = Request::new("GET", "/items/a").json(Value::Null);
    assert!(none.body.is_none());
    let some = Request::new("PATCH", "/items/a").json(json!({"title": "x"}));
    assert_eq!(some.body, Some(json!({"title": "x"})));
}

// Closest test: the one above; it needs no server, and so does this one: a refused link ends a step's `make` with the answer's text.
#[test]
fn an_answer_of_300_or_more_is_an_error_with_its_text_and_a_lower_one_is_not() {
    let said = refused("could not make the link", 400, "no such collection");
    assert_eq!(
        said,
        Err("could not make the link: no such collection".into())
    );
    assert!(refused("x", 300, "moved").is_err());
    assert_eq!(refused("x", 299, "fine"), Ok(()));
}

// The clean-up frames of `target_calls.rs` (issue #530) replace the clean-ups each step wrote by hand: what a frame made is
// gone afterwards whether `make` or `body` failed or passed. They extend this file, the tests of the calls the steps make.

/// The collections the administrator sees.
async fn collections(t: &Target, token: &str) -> String {
    t.send(Some(token), "GET", "/collections", Value::Null)
        .await
        .text
}

/// The ids of the articles whose slug starts with `prefix`.
async fn article_ids(t: &Target, token: &str, prefix: &str) -> Vec<Value> {
    let path = format!("/items/articles?fields=id&limit=-1&filter[slug][_starts_with]={prefix}");
    let found = t.data(token, "GET", &path, Value::Null).await;
    found.as_array().cloned().unwrap_or_default()
}

/// A collection with a name and one text field, as the steps make them.
fn notes(name: &str) -> Value {
    json!({"collection": name, "fields": [{"field": "note", "type": "string"}]})
}

#[tokio::test]
#[ignore = "starts a server in this process (PostgreSQL and Redis); the cloud runs it"]
async fn on_collection_deletes_its_collection_when_make_or_body_fails_and_when_body_passes() {
    let (t, _) = crate::runner::local().await.unwrap();
    let token = t.admin_token().await.unwrap();
    let failed = t
        .on_collection(
            "frame_a",
            async |t: &Target, tok: &str| t.make_collection(tok, notes("frame_a")).await,
            async |tok: &str| -> Result<(), String> {
                assert!(
                    collections(&t, tok).await.contains("frame_a"),
                    "the collection was made"
                );
                Err("the body failed".into())
            },
        )
        .await;
    assert_eq!(failed, Err("the body failed".into()));
    let made_then_failed = t
        .on_collection(
            "frame_b",
            async |t: &Target, tok: &str| {
                t.make_collection(tok, notes("frame_b")).await?;
                Err("make failed after making it".to_string())
            },
            async |_: &str| Ok(()),
        )
        .await;
    assert_eq!(made_then_failed, Err("make failed after making it".into()));
    let passed = t
        .on_collection(
            "frame_c",
            async |t: &Target, tok: &str| t.make_collection(tok, notes("frame_c")).await,
            async |_: &str| Ok(7),
        )
        .await;
    assert_eq!(passed, Ok(7));
    let left = collections(&t, &token).await;
    for name in ["frame_a", "frame_b", "frame_c"] {
        assert!(!left.contains(name), "{name} is left: {left}");
    }
}

#[tokio::test]
#[ignore = "starts a server in this process (PostgreSQL and Redis); the cloud runs it"]
async fn then_drop_deletes_every_collection_named_when_the_body_fails_and_when_it_passes() {
    let (t, _) = crate::runner::local().await.unwrap();
    let token = t.admin_token().await.unwrap();
    let failed = t
        .then_drop(
            &["drop_b", "drop_a"],
            async |tok: &str| -> Result<(), String> {
                t.make_collection(tok, notes("drop_a")).await?;
                t.make_collection(tok, notes("drop_b")).await?;
                Err("the body failed".into())
            },
        )
        .await;
    assert_eq!(failed, Err("the body failed".into()));
    let passed = t
        .then_drop(&["drop_c"], async |tok: &str| {
            t.make_collection(tok, notes("drop_c")).await
        })
        .await;
    assert_eq!(passed, Ok(()));
    let left = collections(&t, &token).await;
    for name in ["drop_a", "drop_b", "drop_c"] {
        assert!(!left.contains(name), "{name} is left: {left}");
    }
}

#[tokio::test]
#[ignore = "starts a server in this process (PostgreSQL and Redis); the cloud runs it"]
async fn on_articles_deletes_its_articles_when_the_body_fails_and_when_it_passes() {
    let (t, _) = crate::runner::local().await.unwrap();
    let token = t.admin_token().await.unwrap();
    let rows = |tag: &str| {
        (1..=2)
            .map(move |n| (format!("Frame {n}"), format!("frame-{n}")))
            .map(move |(title, slug)| (format!("{title} {tag}"), format!("{slug}-{tag}")))
            .collect::<Vec<_>>()
    };
    let failed = t
        .on_articles(rows("x"), async |tok: &str| -> Result<(), String> {
            assert_eq!(
                article_ids(&t, tok, "frame-").await.len(),
                2,
                "the articles were made"
            );
            Err("the body failed".into())
        })
        .await;
    assert_eq!(failed, Err("the body failed".into()));
    assert!(
        article_ids(&t, &token, "frame-").await.is_empty(),
        "after a failed body"
    );
    let passed = t
        .on_articles(rows("y"), async |tok: &str| {
            Ok(article_ids(&t, tok, "frame-").await.len())
        })
        .await;
    assert_eq!(passed, Ok(2));
    assert!(
        article_ids(&t, &token, "frame-").await.is_empty(),
        "after a passed body"
    );
    // The API tokens of a step are made and revoked the same way (issue #1062); their ids are texts, and the list keeps a revoked one.
    let tokens = async |tok: &str| {
        let list = t.data(tok, "GET", "/tokens", Value::Null).await;
        let own = |token: &&Value| {
            token["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("Frame "))
                && token["status"] == "active"
        };
        list.as_array()
            .map_or(0, |all| all.iter().filter(own).count())
    };
    let names = ["Frame one", "Frame two"].map(String::from);
    let failed = t
        .on_tokens(names, async |tok: &str| -> Result<(), String> {
            Err(format!("{} tokens", tokens(tok).await))
        })
        .await;
    assert_eq!(failed, Err("2 tokens".into()));
    assert_eq!(tokens(&token).await, 0, "the tokens are revoked");
}
