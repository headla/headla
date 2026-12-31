//! A scheduled change always ends, and is never made twice (issue #1856), against PostgreSQL: a run that stops in the middle, an end that cannot
//! be written, two runs at the same time, a change that is cancelled while it is made, and one that the database undoes or keeps waiting.
//!
//! The closest test is `a_scheduled_change_waits_for_its_time_runs_once_and_publishes_a_draft_or_sets_fields` in `revision_schedules.rs`. It cannot
//! be extended: one run makes every change there and nothing goes wrong, and the file has no room for seven more cases.

mod revision_helpers;

use headla_core::items::revisions::NewSchedule;
use headla_core::{ApiError, Caller, Key};
use headla_testkit::wait::{wait_for_lock_waiters, LOCKS};
use headla_testkit::{with_env, Env, ADMIN_PW};
use revision_helpers::{at, field, make_due, publish_of};
use serde_json::json;
use sqlx::{Postgres, Transaction};
use std::time::Duration;

const FIRST: Key = Key::Number(1);
const SECOND: Key = Key::Number(2);
const THIRD: Key = Key::Number(3);

async fn admin(env: &Env) -> Caller {
    env.caller("admin@example.com", ADMIN_PW).await.unwrap()
}

/// Set `new` for the article `item`; its key.
async fn set(env: &Env, item: Key, new: &NewSchedule, who: &Caller) -> i64 {
    let set = env.services.revisions.schedule("articles", item, new, who);
    set.await.unwrap().id
}

/// Set the views of the article `item` to 4242 at a time.
async fn views(env: &Env, item: Key, who: &Caller) -> i64 {
    set(env, item, &at("change", Some(json!({"views": 4242}))), who).await
}

/// Set the views of the first article to 4242 and, by a later change, to 4343; the key of the first change.
async fn views_twice(env: &Env, who: &Caller) -> i64 {
    let first = views(env, FIRST, who).await;
    let later = at("change", Some(json!({"views": 4343})));
    set(env, FIRST, &later, who).await;
    first
}

/// How many versions the article has: one more for each time it is changed.
async fn versions(env: &Env, item: Key, who: &Caller) -> usize {
    let all = env.services.revisions.list("articles", item, (50, 0), who);
    all.await.unwrap().len()
}

/// The states of the changes of the article, and the reason of the first.
async fn states(env: &Env, item: Key, who: &Caller) -> (Vec<String>, Option<String>) {
    let all = env.services.revisions.schedules("articles", item, who);
    let all = all.await.unwrap();
    let reason = all.first().and_then(|s| s.error.clone());
    (all.into_iter().map(|s| s.state).collect(), reason)
}

fn only(state: &str) -> (Vec<String>, Option<String>) {
    (vec![state.into()], None)
}

/// Set the publish of a new draft of the article `item`, whose title goes live; its key.
async fn publish(env: &Env, item: Key, who: &Caller) -> i64 {
    let (revisions, title) = (&env.services.revisions, json!({"title": "Goes live"}));
    let draft = revisions.save_draft("articles", item, &title, who).await;
    set(env, item, &publish_of(&draft.unwrap()), who).await
}

/// A transaction that keeps the publish of the draft of `item` waiting: the article and its version are written by then, and nothing is committed.
async fn in_the_middle(env: &Env, item: Key) -> Transaction<'static, Postgres> {
    let mut held = env.db.pool.begin().await.unwrap();
    let draft = "SELECT version FROM headla_drafts WHERE collection = 'articles' AND item_key = $1 FOR UPDATE";
    let draft = sqlx::query(draft).bind(item.to_string());
    draft.fetch_one(&mut *held).await.unwrap();
    held
}

/// From now on the database refuses, with the SQLSTATE `code`, to write the change `id` when `ending` is true.
async fn refuse(env: &Env, id: i64, ending: &str, code: &str) {
    let away = format!(
        "CREATE OR REPLACE FUNCTION away() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'away' USING ERRCODE = '{code}'; END $$;
         CREATE OR REPLACE TRIGGER away BEFORE UPDATE ON headla_schedules FOR EACH ROW WHEN (OLD.id = {id} AND {ending}) EXECUTE FUNCTION away()"
    );
    let refused = sqlx::raw_sql(sqlx::AssertSqlSafe(away));
    refused.execute(&env.db.pool).await.unwrap();
}

async fn refuse_nothing(env: &Env) {
    let back = sqlx::raw_sql("DROP TRIGGER away ON headla_schedules");
    back.execute(&env.db.pool).await.unwrap();
}

/// What only the end of a change that was made does. The end as failed can be written.
const DONE: &str = "NEW.state = 'done'";

#[tokio::test]
async fn a_run_that_stops_in_the_middle_leaves_the_rest_to_the_next_and_none_is_made_twice() {
    with_env(true, |env| async move {
        let who = admin(&env).await;
        let revisions = &env.services.revisions;
        views(&env, FIRST, &who).await;
        publish(&env, SECOND, &who).await;
        views(&env, THIRD, &who).await;
        let mut before = vec![];
        for item in [FIRST, SECOND, THIRD] {
            before.push(versions(&env, item, &who).await);
        }
        make_due(&env).await;

        let mut held = in_the_middle(&env, SECOND).await;
        tokio::select! {
            ran = revisions.run_due() => panic!("the second change did not wait: {ran:?}"),
            _ = wait_for_lock_waiters(&mut held, 1, LOCKS) => {}
        }
        held.commit().await.unwrap();
        assert_eq!(states(&env, FIRST, &who).await, only("done"));
        for item in [SECOND, THIRD] {
            assert_eq!(states(&env, item, &who).await, only("pending"));
        }
        let kept = revisions.draft("articles", SECOND, &who).await.unwrap();
        assert!(kept.is_some(), "the draft waits for the next run");

        assert_eq!(revisions.run_due().await, Ok(2));
        for (item, before) in [FIRST, SECOND, THIRD].into_iter().zip(before) {
            assert_eq!(states(&env, item, &who).await, only("done"));
            assert_eq!(versions(&env, item, &who).await, before + 1, "{item}");
        }
        assert_eq!(field(&env, SECOND, "title", &who).await, "Goes live");
        assert_eq!(revisions.run_due().await, Ok(0));
    })
    .await;
}

#[tokio::test]
async fn an_end_that_cannot_be_written_changes_nothing_and_does_not_stop_the_next_change() {
    with_env(true, |env| async move {
        let who = admin(&env).await;
        let revisions = &env.services.revisions;
        let first = views(&env, FIRST, &who).await;
        views(&env, SECOND, &who).await;
        make_due(&env).await;
        let before = versions(&env, FIRST, &who).await;
        let live = field(&env, FIRST, "views", &who).await;
        // The database refuses each end of the first change, as when it is away for that moment.
        refuse(&env, first, "NEW.state <> OLD.state", "P0001").await;

        assert_eq!(revisions.run_due().await, Ok(1));
        assert_eq!(states(&env, SECOND, &who).await, only("done"));
        assert_eq!(states(&env, FIRST, &who).await, only("pending"));
        assert_eq!(versions(&env, FIRST, &who).await, before);
        assert_eq!(field(&env, FIRST, "views", &who).await, live);

        refuse_nothing(&env).await;
        assert_eq!(revisions.run_due().await, Ok(1));
        assert_eq!(states(&env, FIRST, &who).await, only("done"));
        assert_eq!(versions(&env, FIRST, &who).await, before + 1);
    })
    .await;
}

#[tokio::test]
async fn two_runs_at_the_same_time_make_each_change_once() {
    with_env(true, |env| async move {
        let who = admin(&env).await;
        let revisions = &env.services.revisions;
        publish(&env, FIRST, &who).await;
        views(&env, SECOND, &who).await;
        make_due(&env).await;
        let before = [
            versions(&env, FIRST, &who).await,
            versions(&env, SECOND, &who).await,
        ];
        // Both runs are in the middle of the first change before either can end it.
        let mut held = in_the_middle(&env, FIRST).await;
        let release = async {
            wait_for_lock_waiters(&mut held, 2, LOCKS).await;
            held.commit().await.unwrap();
        };
        let (one, two, ()) = tokio::join!(revisions.run_due(), revisions.run_due(), release);
        assert_eq!(one.unwrap() + two.unwrap(), 2);
        for (item, before) in [FIRST, SECOND].into_iter().zip(before) {
            assert_eq!(states(&env, item, &who).await, only("done"));
            assert_eq!(versions(&env, item, &who).await, before + 1, "{item}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_change_that_is_cancelled_while_it_is_made_is_not_made() {
    with_env(true, |env| async move {
        let who = admin(&env).await;
        let revisions = &env.services.revisions;
        let id = publish(&env, FIRST, &who).await;
        make_due(&env).await;
        let before = versions(&env, FIRST, &who).await;
        let mut held = in_the_middle(&env, FIRST).await;
        let cancel = async {
            wait_for_lock_waiters(&mut held, 1, LOCKS).await;
            // The service would wait for the article, which the change holds.
            let repo = &env.repos.revisions;
            let cancelled = repo.cancel_schedule("articles", FIRST, id).await;
            held.commit().await.unwrap();
            cancelled
        };
        let (ran, cancelled) = tokio::join!(revisions.run_due(), cancel);
        assert_eq!((ran, cancelled), (Ok(0), Ok(true)));
        assert_eq!(states(&env, FIRST, &who).await, only("cancelled"));
        assert_eq!(versions(&env, FIRST, &who).await, before);
        let again = revisions.cancel_schedule("articles", FIRST, id, &who).await;
        assert!(matches!(again, Err(ApiError::NotFound(_))), "{again:?}");
    })
    .await;
}

/// The closest test is `an_end_that_cannot_be_written_changes_nothing_and_does_not_stop_the_next_change`, where no end can be written. It cannot be
/// extended: here the end as failed could be, and must not come.
#[tokio::test]
async fn a_change_the_database_undoes_waits_and_a_later_one_of_the_same_item_waits_behind_it() {
    with_env(true, |env| async move {
        let who = admin(&env).await;
        let revisions = &env.services.revisions;
        let first = views_twice(&env, &who).await;
        views(&env, SECOND, &who).await;
        make_due(&env).await;
        let waits = (vec!["pending".to_string(); 2], None);
        // The connection is lost, none is free, two changes wait for each other, a lock does not come in time.
        for (code, made) in [("57P01", 1), ("53300", 0), ("40P01", 0), ("55P03", 0)] {
            refuse(&env, first, DONE, code).await;
            assert_eq!(revisions.run_due().await, Ok(made), "{code}");
            assert_eq!(states(&env, FIRST, &who).await, waits, "{code}");
        }
        assert_eq!(states(&env, SECOND, &who).await, only("done"));
        refuse_nothing(&env).await;
        assert_eq!(revisions.run_due().await, Ok(2));
        assert_eq!(field(&env, FIRST, "views", &who).await, 4343, "in order");
    })
    .await;
}

/// The closest test is the one above, whose change is made in the end. It cannot be extended: this one never is.
#[tokio::test]
async fn a_change_that_was_tried_ten_times_ends_as_failed_and_the_later_one_of_its_item_is_made() {
    with_env(true, |env| async move {
        let who = admin(&env).await;
        let revisions = &env.services.revisions;
        let first = views_twice(&env, &who).await;
        make_due(&env).await;
        let before = versions(&env, FIRST, &who).await;
        refuse(&env, first, DONE, "57P01").await;
        for run in 1..=10 {
            assert_eq!(revisions.run_due().await, Ok(0), "run {run}");
        }
        assert_eq!(revisions.run_due().await, Ok(2));
        let all = revisions.schedules("articles", FIRST, &who).await.unwrap();
        let ends = all.into_iter().map(|s| (s.state, s.error));
        let why = "This change was tried 10 times and could not be made. Look at the item, then set the change again.";
        let failed = ("failed".to_string(), Some(why.to_string()));
        assert_eq!(ends.collect::<Vec<_>>(), [failed, ("done".into(), None)]);
        assert_eq!(versions(&env, FIRST, &who).await, before + 1);
    })
    .await;
}

/// The closest test is `two_runs_at_the_same_time_make_each_change_once`, whose lock goes. It cannot be extended: this lock stays longer than a
/// query may take, which needs services with a short limit.
#[tokio::test]
async fn a_change_that_waits_for_a_lock_gives_the_others_their_turn_and_is_tried_again() {
    with_env(true, |env| async move {
        let who = admin(&env).await;
        views(&env, FIRST, &who).await;
        views(&env, SECOND, &who).await;
        make_due(&env).await;
        let (short, _one) = env.services_with_limit(Duration::from_secs(2));
        let locked = "SELECT id FROM articles WHERE id = 1 FOR UPDATE";
        let held = env.open_beside(locked).await;
        let ran = tokio::time::timeout(LOCKS * 4, short.revisions.run_due()).await;
        // Who lists the changes of an item waits for its lock too.
        held.rollback().await.unwrap();
        assert_eq!(ran.expect("the run does not wait for the lock"), Ok(1));
        assert_eq!(states(&env, FIRST, &who).await, only("pending"));
        assert_eq!(states(&env, SECOND, &who).await, only("done"));
        assert_eq!(env.services.revisions.run_due().await, Ok(1));
        assert_eq!(states(&env, FIRST, &who).await, only("done"));
    })
    .await;
}
