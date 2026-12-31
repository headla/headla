//! What Headla keeps of an item (its versions, its draft and its scheduled changes) goes with it when the database deletes it with another one
//! (issue #1852): through two cascades, for a file, when the person who deletes may not see the item, and in a project made before that.
//!
//! The closest test is `with_cascade_deleting_the_target_deletes_the_item_that_holds_the_link` in `one_to_one_rules.rs`, which has the one
//! cascade of a one-to-one. It cannot be extended: the two tests here need a longer chain, another caller and a project of the last release.

mod collections_common;
mod presets_common;
mod revision_helpers;

use collections_common::{text_file, titled};
use headla_core::model::recipes::RelationRequest;
use headla_core::model::rename::Change;
use headla_core::{ApiError, Caller, Key, Query};
use headla_services::RenameRequest;
use headla_testkit::{with_env, Env, AUTHOR_PW, RELEASE_SCHEMA};
use presets_common::limit;
use revision_helpers::{kept, saved_for_later};
use serde_json::json;

/// Every item of `from` holds a link to one of `to` and goes with it.
async fn goes_with(env: &Env, from: &str, to: &str) {
    let request = RelationRequest {
        collection: from.into(),
        related: to.into(),
        field: Some("holder".into()),
        on_delete: Some("CASCADE".into()),
        ..Default::default()
    };
    let sys = Caller::system(None);
    let made = env.services.schema.create_relation("o2o", &request, &sys);
    made.await.unwrap();
}

/// Members, the profile of a member (its keys are UUIDs), and the badge and the picture of a profile, each deleted with what it belongs to.
async fn collections(env: &Env) {
    let (schema, sys) = (&env.services.schema, Caller::system(None));
    for (name, id_type) in [
        ("members", "number"),
        ("cards", "uuid4"),
        ("badges", "text"),
    ] {
        let made = schema.create_collection(titled(name, id_type), &sys);
        made.await.unwrap();
    }
    // Renamed after it was made: what belongs to an item is found under the name the collection has now.
    let change = Change::Collection {
        old: "cards".into(),
        new: "profiles".into(),
    };
    let request = RenameRequest { alias_days: 0 };
    let renamed = schema.rename(change, request, &sys).await;
    renamed.unwrap();
    for (from, to) in [
        ("profiles", "members"),
        ("badges", "profiles"),
        ("files", "profiles"),
    ] {
        goes_with(env, from, to).await;
    }
}

/// One item of each collection, linked to each other, and a draft and a scheduled change of each.
async fn chain(env: &Env, title: &str) -> [(&'static str, Key); 4] {
    let (items, sys) = (&env.services.items, Caller::system(None));
    let member = json!({"title": title});
    let member = items.create("members", &member, &sys).await.unwrap();
    let profile = json!({"title": title, "holder": member});
    let profile = items.create("profiles", &profile, &sys).await.unwrap();
    let badge = json!({"id": title, "title": title, "holder": profile});
    let badge = items.create("badges", &badge, &sys).await.unwrap();
    let file = text_file(env, title).await;
    let link = json!({"holder": profile});
    items.update("files", file, &link, &sys).await.unwrap();
    let chain = [
        ("members", member),
        ("profiles", profile),
        ("badges", badge),
        ("files", file),
    ];
    for (coll, id) in chain {
        saved_for_later(env, coll, id, json!({"title": "Later"})).await;
    }
    chain
}

#[tokio::test]
async fn a_chain_of_cascades_takes_what_is_kept_of_items_the_person_may_not_see() {
    with_env(true, |env| async move {
        collections(&env).await;
        let gone = chain(&env, "goes").await;
        let stays = chain(&env, "stays").await;
        for privilege in ["select", "delete"] {
            limit(&env, "author", ("members", privilege), None).await;
        }
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let items = &env.services.items;
        let unseen = items
            .get("profiles", gone[1].1, &Query::default(), &author)
            .await;
        assert!(matches!(unseen, Err(ApiError::Forbidden)), "{unseen:?}");
        items.delete("members", gone[0].1, &author).await.unwrap();
        for (coll, id) in gone {
            assert_eq!(kept(&env, coll, id).await, (0, 0, 0), "{coll} {id}");
        }
        for (coll, id) in stays {
            let versions = if coll == "files" { 2 } else { 1 };
            assert_eq!(kept(&env, coll, id).await, (versions, 1, 1), "{coll} {id}");
        }
    })
    .await;
}

/// The project of the last release, in which a profile (`fx_profiles` 999) went with its member and left everything behind.
#[tokio::test]
async fn an_upgrade_forgets_what_older_builds_left_behind_and_keeps_the_rest() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let path =
        headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../../release/fixture.sql");
    let mut dump = std::fs::read_to_string(path).unwrap();
    // A release file made after this rule holds its triggers; the copy stands for a database from before it.
    for table in ["fx_profiles", "articles"] {
        for trigger in ["headla_items_deleted", "headla_items_truncated"] {
            dump.push_str(&format!(
                "DROP TRIGGER IF EXISTS {trigger} ON {RELEASE_SCHEMA}.{table};\n"
            ));
        }
    }
    for (table, columns, values) in [
        ("revisions", "version, action, data", "1, 'create', '{}'"),
        ("drafts", "data", "'{}'"),
        ("schedules", "run_at, action", "now(), 'change'"),
    ] {
        dump.push_str(&format!(
            "INSERT INTO {RELEASE_SCHEMA}.headla_{table} (collection, item_key, {columns}) VALUES ('fx_profiles', '999', {values});\n"
        ));
    }
    let env = Env::restored(&dump).await.expect("the release upgrades");
    let left = kept(&env, "fx_profiles", Key::Number(999)).await;
    let article = kept(&env, "articles", Key::Number(1)).await;
    let sys = Caller::system(None);
    let profile = "SELECT id, member FROM fx_profiles WHERE member IS NOT NULL LIMIT 1";
    let (profile, member): (i64, i64) = sqlx::query_as(profile)
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
    saved_for_later(
        &env,
        "fx_profiles",
        profile.into(),
        json!({"member": member}),
    )
    .await;
    let deleted = env
        .services
        .items
        .delete("fx_members", member.into(), &sys)
        .await;
    let after = kept(&env, "fx_profiles", profile.into()).await;
    env.close().await;
    assert_eq!(left, (0, 0, 0));
    assert!(
        article.0 > 0 && article.1 == 1 && article.2 > 0,
        "{article:?}"
    );
    assert_eq!((deleted, after), (Ok(()), (0, 0, 0)));
}
