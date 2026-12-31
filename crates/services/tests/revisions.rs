//! Revisions of items against PostgreSQL (issue #26): every change saves a version that is compared and put back, a revision is shown only with the
//! columns the caller may read, only the newest versions are kept, and a deleted item takes its versions with it.
//! `revision_model_changes.rs` puts versions back after the data model changed.

mod revision_helpers;

use headla_core::{ApiError, Caller, Key};
use headla_services::Upload;
use headla_testkit::{with_env, Env, ADMIN_PW, AUTHOR_PW};
use revision_helpers::{rename, title_of, ITEM};
use serde_json::json;

#[tokio::test]
async fn every_change_saves_a_version_that_is_compared_and_put_back() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let revisions = &env.services.revisions;
        let start = revisions
            .list("articles", ITEM, (50, 0), &admin)
            .await
            .unwrap();
        let first = title_of(&env, &admin).await;
        rename(&env, &admin, "Second title").await;
        rename(&env, &admin, "Third title").await;
        let all = revisions
            .list("articles", ITEM, (50, 0), &admin)
            .await
            .unwrap();
        assert_eq!(all.len(), start.len() + 2);
        let (newest, before) = (&all[0], &all[1]);
        assert_eq!(
            (newest.version, newest.action.as_str()),
            (before.version + 1, "update")
        );
        assert_eq!(
            (
                newest.before["title"].clone(),
                newest.after["title"].clone()
            ),
            (json!("Second title"), json!("Third title"))
        );
        assert_eq!(newest.data["title"], "Third title");
        assert_eq!(
            newest.user.as_deref(),
            Some(admin.user.as_deref().unwrap_or_default())
        );
        assert!(newest.created_at.ends_with('Z') && newest.data["slug"].is_string());
        // The first version is the one the item was made with, and putting it back is a new version.
        let made = all.last().unwrap();
        assert_eq!(
            (made.version, made.data["title"].clone()),
            (1, json!(first))
        );
        revisions
            .restore("articles", ITEM, 1, &admin)
            .await
            .unwrap();
        assert_eq!(title_of(&env, &admin).await, first);
        let again = revisions
            .list("articles", ITEM, (50, 0), &admin)
            .await
            .unwrap();
        assert_eq!(
            (again.len(), again[0].version),
            (all.len() + 1, newest.version + 1)
        );
        let missing = revisions.restore("articles", ITEM, 99, &admin).await;
        assert!(matches!(missing, Err(ApiError::NotFound(_))), "{missing:?}");
    })
    .await;
}

/// A caller whose role may read two columns of the articles and change them, and nothing else: the public role's grants, which
/// every caller also holds (issue #576), are taken away first.
async fn titles_only_reader(env: &Env, admin: &Caller) -> Caller {
    env.without_public_grants(admin).await.unwrap();
    let roles = &env.services.roles;
    let id = roles.create("Titles only", "check", admin).await.unwrap();
    roles
        .set_grant(
            &id,
            "articles",
            "select",
            Some("allow"),
            Some(vec!["id".into(), "title".into()]),
            admin,
        )
        .await
        .unwrap();
    roles
        .set_grant(&id, "articles", "update", Some("allow"), None, admin)
        .await
        .unwrap();
    let mut reader = Caller::anon();
    reader.token = Some("reader".into());
    reader.roles = vec![id];
    reader
}

/// The author reads article 2, which is published and somebody else's, and is told why its versions are not shown and cannot be put back;
/// article 3, a draft of somebody else, is not found (issue #1465).
async fn the_author_is_refused_with_the_reason(env: &Env) {
    let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
    let revisions = &env.services.revisions;
    let reason =
        "Not allowed by the row policies: your role may change only articles that are yours.";
    let list = revisions.list("articles", ITEM, (50, 0), &author).await;
    assert!(
        matches!(&list, Err(ApiError::ForbiddenBecause(m)) if m == reason),
        "{list:?}"
    );
    let restored = revisions.restore("articles", ITEM, 1, &author).await;
    assert!(
        matches!(&restored, Err(ApiError::ForbiddenBecause(m)) if m == reason),
        "{restored:?}"
    );
    let hidden = revisions
        .list("articles", Key::Number(3), (50, 0), &author)
        .await;
    assert!(matches!(hidden, Err(ApiError::NotFound(_))), "{hidden:?}");
}

#[tokio::test]
async fn a_revision_is_shown_only_to_who_may_read_the_item_and_only_with_their_columns() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        rename(&env, &admin, "Visible title").await;
        the_author_is_refused_with_the_reason(&env).await;
        let reader = titles_only_reader(&env, &admin).await;
        let seen = env
            .services
            .revisions
            .list("articles", ITEM, (50, 0), &reader)
            .await
            .unwrap();
        let keys: Vec<&String> = seen[0].data.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            ["id", "title"],
            "only the readable columns of the row"
        );
        assert!(seen[0]
            .after
            .as_object()
            .unwrap()
            .keys()
            .all(|k| k == "title"));
        let nothing = env
            .services
            .revisions
            .restore("articles", ITEM, 1, &Caller::anon())
            .await;
        assert!(matches!(nothing, Err(ApiError::Forbidden)), "{nothing:?}");
        let visitor = env
            .services
            .revisions
            .list("authors", Key::Number(1), (50, 0), &Caller::anon())
            .await;
        // A visitor may read the public authors and still does not see who changed them, when, or what is unpublished.
        assert!(matches!(visitor, Err(ApiError::Forbidden)), "{visitor:?}");
        let draft = env
            .services
            .revisions
            .draft("authors", Key::Number(1), &Caller::anon())
            .await;
        assert!(matches!(draft, Err(ApiError::Forbidden)), "{draft:?}");
    })
    .await;
}

#[tokio::test]
async fn only_the_newest_versions_are_kept_and_a_deleted_item_takes_its_versions_with_it() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let revisions = &env.services.revisions;
        for n in 1..=4 {
            rename(&env, &admin, &format!("Title {n}")).await;
        }
        assert!(revisions.prune(2).await.unwrap() >= 3);
        let kept = revisions.list("articles", ITEM, (50, 0), &admin).await.unwrap();
        assert_eq!(kept.iter().map(|r| r.data["title"].clone()).collect::<Vec<_>>(), [json!("Title 4"), json!("Title 3")]);
        assert_eq!(revisions.prune(0).await.unwrap(), 0, "0 keeps all of them");
        let id = env.services.items.create("articles", &json!({"title": "Short lived", "slug": "short-lived-rev"}), &admin).await.unwrap();
        env.services.revisions.save_draft("articles", id, &json!({"views": 3}), &admin).await.unwrap();
        env.services.items.delete("articles", id, &admin).await.unwrap();
        let (n,): (i64,) = sqlx::query_as("SELECT (SELECT count(*) FROM headla_revisions WHERE collection = 'articles' AND item_key = $1) + (SELECT count(*) FROM headla_drafts WHERE collection = 'articles' AND item_key = $1)")
            .bind(id.to_string())
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(n, 0);
    })
    .await;
}

/// Issue #1436. The closest test is `every_change_saves_a_version_that_is_compared_and_put_back`, which puts an article back through the
/// item service; a file goes back through the file service, which cleans what it writes and leaves the facts of the bytes alone.
#[tokio::test]
async fn a_version_of_a_file_is_put_back_without_the_facts_of_its_bytes() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let (files, items) = (&env.services.files, &env.services.items);
        let up = Upload {
            filename: "notes.txt".into(),
            description: Some("As it was".into()),
            bytes: b"plain words".to_vec(),
            ..Upload::default()
        };
        let made = files.upload(up, &admin).await.unwrap();
        let id = made["id"].as_i64().unwrap();
        // Written as an item, the way a project could change every field of a file before issue #1378.
        let other = json!({"title": "Other", "filename": "../b.exe", "description": null, "type": "text/x-later", "size": 5});
        let system = Caller::system(None);
        items.update("files", id.into(), &other, &system).await.unwrap();
        let back = files.restore(id, 1, &admin).await.unwrap();
        for own in ["title", "filename", "description", "storage", "checksum"] {
            assert_eq!(back[own], made[own], "{own}");
        }
        assert_eq!((&back["type"], &back["size"]), (&json!("text/x-later"), &json!(5)));
        let cleaned = files.restore(id, 2, &admin).await.unwrap();
        assert_eq!((&cleaned["title"], &cleaned["filename"]), (&json!("Other"), &json!("b.exe.txt")));
        let missing = files.restore(id, 99, &admin).await;
        assert!(matches!(missing, Err(ApiError::NotFound(_))), "{missing:?}");
        let visitor = files.restore(id, 1, &Caller::anon()).await;
        assert!(matches!(visitor, Err(ApiError::Forbidden)), "{visitor:?}");
    })
    .await;
}
