//! A scheduled change ends as failed only when the present data model refuses it (issue #1931), against PostgreSQL: one that is checked with an old
//! data model, or whose draft gets another name for a field while it is published, waits for the next run.
//!
//! The closest test is `a_change_the_database_undoes_waits_and_a_later_one_of_the_same_item_waits_behind_it` in `schedule_stops.rs`. It cannot be
//! extended: its data model stays as it is, and that file is at the size limit.

mod revision_helpers;

use headla_core::items::revisions::NewSchedule;
use headla_core::model::rename::{apply, Change};
use headla_core::{Audit, Caller, Key};
use headla_testkit::wait::{wait_for_lock_waiters, LOCKS};
use headla_testkit::{with_env, Env, ADMIN_PW};
use revision_helpers::{at, field, make_due, publish_of};
use serde_json::json;

const PUBLISHED: Key = Key::Number(1);
const CHANGED: Key = Key::Number(2);
const REFUSED: Key = Key::Number(3);

async fn set(env: &Env, item: Key, new: &NewSchedule, who: &Caller) {
    let set = env.services.revisions.schedule("articles", item, new, who);
    set.await.unwrap();
}

/// Set the publish of a draft of the article with another title.
async fn publish(env: &Env, item: Key, title: &str, who: &Caller) {
    let (revisions, data) = (&env.services.revisions, json!({ "title": title }));
    let draft = revisions.save_draft("articles", item, &data, who);
    set(env, item, &publish_of(&draft.await.unwrap()), who).await;
}

/// The state of the only change of the article, and whether a reason is kept.
async fn state(env: &Env, item: Key, who: &Caller) -> (String, bool) {
    let all = env.services.revisions.schedules("articles", item, who);
    let only = all.await.unwrap().remove(0);
    (only.state, only.error.is_some())
}

/// The title of the articles is their headline and their views are gone, both just now: the cache still has the data model from before.
async fn model_changed_behind_the_cache(env: &Env) {
    let audit = |action| Audit::new(&Caller::system(None), action, "fields", "articles");
    let (schema, snapshots) = (&env.repos.schema, &env.repos.snapshots);
    let gone = schema.delete_field("articles", "views", audit("delete"));
    gone.await.unwrap();
    let change = Change::Field {
        collection: "articles".into(),
        old: "title".into(),
        new: "headline".into(),
    };
    let after = apply(&snapshots.load().await.unwrap(), &change, None, 0);
    let renamed = schema.rename(&change, &after, None, audit("rename"));
    renamed.await.unwrap();
}

#[tokio::test]
async fn changes_checked_with_an_old_data_model_wait_and_the_next_run_makes_or_refuses_them() {
    with_env(true, |env| async move {
        assert!(env.cache.is_up().await, "this test needs Redis (REDIS_URL)");
        let who = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let revisions = &env.services.revisions;
        publish(&env, PUBLISHED, "Goes live", &who).await;
        let titled = at("change", Some(json!({"title": "Is set"})));
        set(&env, CHANGED, &titled, &who).await;
        let viewed = at("change", Some(json!({"views": 4242})));
        set(&env, REFUSED, &viewed, &who).await;
        make_due(&env).await;
        // The cache has the data model as it is now, and keeps it.
        env.services.ctx.access().await.unwrap();
        model_changed_behind_the_cache(&env).await;

        assert_eq!(revisions.run_due().await, Ok(0));
        env.services.ctx.written().await;
        for item in [PUBLISHED, CHANGED, REFUSED] {
            let waits = ("pending".to_string(), false);
            assert_eq!(state(&env, item, &who).await, waits, "{item}");
        }

        assert_eq!(revisions.run_due().await, Ok(3));
        for (item, headline) in [(PUBLISHED, "Goes live"), (CHANGED, "Is set")] {
            assert_eq!(state(&env, item, &who).await, ("done".into(), false));
            assert_eq!(field(&env, item, "headline", &who).await, headline);
        }
        assert_eq!(state(&env, REFUSED, &who).await, ("failed".into(), true));
    })
    .await;
}

/// Let the database refuse the end of every change that is made, or let it be again.
async fn refuse_the_end(env: &Env, refused: bool) {
    let sql = if refused {
        "CREATE FUNCTION refused() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$;
         CREATE TRIGGER refused BEFORE UPDATE ON headla_schedules FOR EACH ROW WHEN (NEW.state = 'done') EXECUTE FUNCTION refused()"
    } else {
        "DROP TRIGGER refused ON headla_schedules"
    };
    sqlx::raw_sql(sql).execute(&env.db.pool).await.unwrap();
}

/// The closest test is the one above. It cannot be extended: there the old data model is what makes a change wait, and here the data model stays
/// the same, so only the names of the fields of the draft can.
#[tokio::test]
async fn a_publish_whose_draft_gets_another_name_for_a_field_while_it_is_made_waits() {
    with_env(true, |env| async move {
        let who = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let revisions = &env.services.revisions;
        publish(&env, PUBLISHED, "goes-live", &who).await;
        publish(&env, REFUSED, "Never", &who).await;
        make_due(&env).await;
        refuse_the_end(&env, true).await;
        // The publish has read the draft and waits for it when the field gets its new name.
        let mut held = env.db.pool.begin().await.unwrap();
        let rename = "UPDATE headla_drafts SET data = jsonb_build_object('slug', data -> 'title') WHERE item_key = '1'";
        sqlx::query(rename).execute(&mut *held).await.unwrap();
        let release = async {
            wait_for_lock_waiters(&mut held, 1, LOCKS).await;
            held.commit().await.unwrap();
        };
        let (ran, ()) = tokio::join!(revisions.run_due(), release);
        // The other draft has the names it had, so its publish is refused for good.
        assert_eq!(ran, Ok(1));
        assert_eq!(state(&env, REFUSED, &who).await, ("failed".into(), true));
        assert_eq!(
            state(&env, PUBLISHED, &who).await,
            ("pending".into(), false)
        );

        refuse_the_end(&env, false).await;
        assert_eq!(revisions.run_due().await, Ok(1));
        assert_eq!(state(&env, PUBLISHED, &who).await, ("done".into(), false));
        assert_eq!(field(&env, PUBLISHED, "slug", &who).await, "goes-live");
    })
    .await;
}
