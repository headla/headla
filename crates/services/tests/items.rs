//! Items CRUD with permissions against real PostgreSQL and Redis.

use headla_core::{ApiError, Caller, Key, Query};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};

fn len(v: &Value) -> usize {
    v.as_array().map(|a| a.len()).unwrap_or(0)
}

#[tokio::test]
async fn editor_creates_reads_updates_and_deletes() {
    with_env(true, |env| async move {
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let items = &env.services.items;
        let body = json!({"title": "Integration", "slug": "integration", "views": "5"});
        let id = items.create("articles", &body, &editor).await.unwrap();
        let read = items
            .get("articles", id, &Query::default(), &editor)
            .await
            .unwrap();
        assert_eq!(
            (read["views"].clone(), read["status"].clone()),
            (json!(5), json!("draft"))
        );
        items
            .update("articles", id, &json!({"views": 9}), &editor)
            .await
            .unwrap();
        let read = items
            .get("articles", id, &Query::default(), &editor)
            .await
            .unwrap();
        assert_eq!(read["views"], 9);
        // The publish date is filled in when the status becomes published (issue #317), once, and not when the status stays as it was.
        let when = |item: &Value| item["published_on"].clone();
        assert_eq!(when(&read), Value::Null);
        items
            .update("articles", id, &json!({"views": 10}), &editor)
            .await
            .unwrap();
        items
            .update("articles", id, &json!({"status": "published"}), &editor)
            .await
            .unwrap();
        let published = items
            .get("articles", id, &Query::default(), &editor)
            .await
            .unwrap();
        assert_ne!(when(&published), Value::Null);
        for status in ["draft", "published"] {
            items
                .update("articles", id, &json!({"status": status}), &editor)
                .await
                .unwrap();
        }
        let again = items
            .get("articles", id, &Query::default(), &editor)
            .await
            .unwrap();
        assert_eq!(when(&again), when(&published));
        items.delete("articles", id, &editor).await.unwrap();
        let gone = items.get("articles", id, &Query::default(), &editor).await;
        assert!(matches!(gone, Err(ApiError::NotFound(_))));
    })
    .await;
}

#[tokio::test]
async fn anonymous_callers_only_read_published_articles() {
    with_env(true, |env| async move {
        let items = &env.services.items;
        let anon = Caller::anon();
        let (data, _) = items
            .list("articles", &Query::default(), &anon)
            .await
            .unwrap();
        assert_eq!(len(&data), 3);
        assert!(data
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["status"] == "published"));
        let made = items
            .create("articles", &json!({"title": "x"}), &anon)
            .await;
        assert!(matches!(made, Err(ApiError::Forbidden)));
        assert!(matches!(
            items.delete("articles", Key::Number(1), &anon).await,
            Err(ApiError::Forbidden)
        ));
        let draft = items
            .get("articles", Key::Number(3), &Query::default(), &anon)
            .await;
        assert!(
            matches!(draft, Err(ApiError::NotFound(_))),
            "a hidden draft looks missing"
        );
    })
    .await;
}

#[tokio::test]
async fn authors_only_change_their_own_articles() {
    with_env(true, |env| async move {
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let items = &env.services.items;
        // Article 3 is another author's draft: row-level security hides it, so it is not found.
        let taken = json!({"title": "Taken"});
        let hidden = items
            .update("articles", Key::Number(3), &taken, &author)
            .await;
        assert!(matches!(hidden, Err(ApiError::NotFound(_))), "{hidden:?}");
        // Article 2 is another author's published article: the author reads it, so the change is refused with the reason (issue #578).
        let theirs = items
            .update("articles", Key::Number(2), &taken, &author)
            .await;
        let reason =
            "Not allowed by the row policies: your role may change only articles that are yours.";
        assert!(
            matches!(&theirs, Err(ApiError::ForbiddenBecause(m)) if m == reason),
            "{theirs:?}"
        );
        assert!(items
            .update(
                "articles",
                Key::Number(1),
                &json!({"title": "Mine"}),
                &author
            )
            .await
            .is_ok());
        let foreign = json!({"title": "Not mine", "slug": "not-mine", "author": 2});
        let refused = items.create("articles", &foreign, &author).await;
        assert!(
            matches!(refused, Err(ApiError::ForbiddenBecause(m)) if m.contains("row policies"))
        );
        // An article with no author is refused too, and the answer names the field (issue #317).
        let nameless = items
            .create(
                "articles",
                &json!({"title": "No author", "slug": "no-author"}),
                &author,
            )
            .await;
        match nameless {
            Err(ApiError::Invalid(list)) => assert_eq!(list[0].field, "author"),
            other => panic!("{other:?}"),
        }
        let (data, _) = items
            .list("articles", &Query::default(), &author)
            .await
            .unwrap();
        assert_eq!(len(&data), 4, "published plus own drafts");
    })
    .await;
}

/// Issue #1446. The closest test is `authors_only_change_their_own_articles` above, which sets up the same author; it cannot be extended,
/// because it is already past 50 lines.
#[tokio::test]
async fn a_list_with_an_item_a_row_policy_refuses_changes_no_item_and_logs_nothing() {
    with_env(true, |env| async move {
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let items = &env.services.items;
        let state = || async {
            let sql = "SELECT (SELECT title FROM articles WHERE id = 1), (SELECT count(*) FROM headla_activity),
                 (SELECT count(*) FROM headla_revisions), (SELECT count(*) FROM headla_outbox), (SELECT count(*) FROM articles)";
            let row: (String, i64, i64, i64, i64) =
                sqlx::query_as(sql).fetch_one(&env.db.pool).await.unwrap();
            row
        };
        let before = state().await;
        let mine = json!({"title": "Mine"});
        let change = |id: &str, data| vec![("1".to_string(), &mine), (id.to_string(), data)];
        // Article 3 is hidden from the author, article 2 can be read but not changed, and article 1 may not be handed over (the CHECK).
        let hand_over = json!({"author": 2});
        let hidden = items.update_many("articles", &change("3", &mine), &author).await;
        assert!(matches!(hidden, Err(ApiError::NotFound(_))), "{hidden:?}");
        let refusals = [
            (change("2", &mine), "your role may change only articles that are yours."),
            (change("1", &hand_over), "your role may change articles only in a way that keeps them yours."),
        ];
        for (list, reason) in refusals {
            let refused = items.update_many("articles", &list, &author).await;
            let why = format!("Not allowed by the row policies: {reason}");
            assert_eq!(refused, Err(ApiError::ForbiddenBecause(why)));
        }
        // New articles (issue #1556): the last one is another author's (a row policy), or has the slug of the first (a unique field).
        let new = |slug: &str, author| json!({"title": "New", "slug": slug, "author": author});
        let theirs = items.create_many("articles", &[new("a", 1), new("b", 2)], &author).await;
        let why = "Not allowed by the row policies: your role may add only articles that are yours.";
        assert_eq!(theirs, Err(ApiError::ForbiddenBecause(why.into())));
        // Two of the list share it, or an article that is there has it: the refusal is the one of a single new article.
        let taken = new("getting-started", 1);
        let alone = items.create("articles", &taken, &author).await.map(|id| vec![id]);
        assert!(alone.is_err());
        for list in [[new("a", 1), new("a", 1)], [new("a", 1), taken]] {
            assert_eq!(items.create_many("articles", &list, &author).await, alone);
        }
        assert_eq!(state().await, before, "nothing changed, nothing logged, nothing queued");
        let done = items.update_many("articles", &change("1", &mine), &author).await;
        assert_eq!(done, Ok(vec![Key::Number(1); 2]));
        let after = state().await;
        assert_eq!((after.0.as_str(), after.1, after.2), ("Mine", before.1 + 2, before.2 + 2));
        let made = items.create_many("articles", &[new("a", 1), new("b", 1)], &author).await;
        assert_eq!(made.map(|ids| ids.len()), Ok(2));
        let last = state().await;
        assert_eq!((last.1, last.2, last.4), (after.1 + 2, after.2 + 2, before.4 + 2));
    })
    .await;
}

// The closest test is `authors_only_change_their_own_articles` above, which sets up the same author; it cannot be extended, because it
// is already past 50 lines.
#[tokio::test]
async fn an_author_is_told_what_they_may_do_with_their_own_article() {
    with_env(true, |env| async move {
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let items = &env.services.items;
        // Issue #555: what the author may do with their own article 1, asked before any write. The row policies allow the change; the
        // author role has no delete grant, so the two answers differ. Only "update" and "delete" are rights of an item.
        let may =
            |privilege: &'static str| items.may("articles", Key::Number(1), privilege, &author);
        assert_eq!(may("update").await.ok(), Some(true));
        assert_eq!(may("delete").await.ok(), Some(false));
        // Issue #799: handing the own article to another author passes the USING (it is the author's) and fails the CHECK on the new
        // author, so the author is told the change must keep it theirs, never that it is not theirs.
        let hand_over = json!({"author": 2});
        let refused = items.update("articles", Key::Number(1), &hand_over, &author).await;
        let reason = "Not allowed by the row policies: your role may change articles only in a way that keeps them yours.";
        assert!(
            matches!(&refused, Err(ApiError::ForbiddenBecause(m)) if m == reason),
            "{refused:?}"
        );
        for other in ["read", "create"] {
            let bad = may(other).await;
            assert!(
                matches!(bad, Err(ApiError::InvalidQuery(_))),
                "{other}: {bad:?}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn single_items_and_validation() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let items = &env.services.items;
        let id = items
            .upsert_single("site_settings", &json!({"tagline": "New"}), &admin)
            .await
            .unwrap();
        let (data, _) = items
            .list("site_settings", &Query::default(), &admin)
            .await
            .unwrap();
        assert_eq!(
            (Key::read_value(&data["id"]), data["tagline"].clone()),
            (Some(id), json!("New"))
        );
        let bad = items
            .create("articles", &json!({"title": "t", "status": "gone"}), &admin)
            .await;
        assert!(matches!(bad, Err(ApiError::Invalid(_))));
        let dup = items
            .create(
                "articles",
                &json!({"title": "t", "slug": "getting-started"}),
                &admin,
            )
            .await;
        assert!(matches!(dup, Err(ApiError::Duplicate(_))));
    })
    .await;
}
