//! The Redis cache: a repeat read is a hit, a write invalidates, and reads
//! still work with Redis down. A read whose rows change with the time is never cached.

mod today_common;

use headla_core::demo::EDITOR_ROLE_ID;
use headla_core::{Caller, Key, Query};
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use today_common::{events, plant, public_reads_from_today_on};

#[tokio::test]
async fn repeat_reads_hit_and_writes_invalidate() {
    with_env(true, |env| async move {
        assert!(
            env.cache.is_up().await,
            "these tests need Redis (REDIS_URL)"
        );
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let items = &env.services.items;
        let q = Query::default();
        let hits = || env.cache.stats.hits.load(Ordering::Relaxed);
        let first = items
            .get("articles", Key::Number(1), &q, &admin)
            .await
            .unwrap();
        let before = hits();
        let second = items
            .get("articles", Key::Number(1), &q, &admin)
            .await
            .unwrap();
        assert!(hits() > before, "the repeat read came from Redis");
        assert_eq!(first, second);
        let generation = env.cache.generation().await;
        items
            .update("articles", Key::Number(1), &json!({"views": 4321}), &admin)
            .await
            .unwrap();
        assert!(
            env.cache.generation().await > generation,
            "the write bumped the generation"
        );
        let after = items
            .get("articles", Key::Number(1), &q, &admin)
            .await
            .unwrap();
        assert_eq!(after["views"], 4321);
    })
    .await;
}

#[tokio::test]
async fn reads_work_with_redis_down() {
    with_env(true, |env| async move {
        let offline = env.offline_services();
        assert!(!offline.ctx.cache.is_up().await);
        let sys = Caller::system(None);
        let (data, _) = offline
            .items
            .list("articles", &Query::default(), &sys)
            .await
            .unwrap();
        assert_eq!(data.as_array().map(|a| a.len()), Some(6));
        let id = offline
            .items
            .create("articles", &json!({"title": "offline"}), &sys)
            .await
            .unwrap();
        // The online services see the new row: nothing stale was served.
        let read = env
            .services
            .items
            .get("articles", id, &Query::default(), &sys)
            .await
            .unwrap();
        assert_eq!(read["title"], "offline");
    })
    .await;
}

/// Issue #1166. The closest test is `repeat_reads_hit_and_writes_invalidate` above, whose rows change only when somebody writes. Here
/// time alone changes them. A test cannot move the clock of the database, so a row is written past the services, which clears no
/// cache: a read that finds it came from the database.
#[tokio::test]
async fn a_read_about_a_moment_never_comes_from_the_cache() {
    with_env(true, |env| async move {
        assert!(env.cache.is_up().await, "this test needs Redis (REDIS_URL)");
        public_reads_from_today_on(&env).await;
        let (anon, sys) = (Caller::anon(), Caller::system(None));
        let since = |from: Value| Some(json!({"starts_at": {"_gte": from}}));
        let nested = json!({"_or": [{"starts_at": {"_gt": {"_fn": "now"}}}]});
        let mut moment = 4_000_000_000;
        for (who, filter, fresh) in [
            (&anon, None, true),
            (&sys, since(json!({"_fn": "today"})), true),
            (&sys, since(json!({"_fn": "today", "offset": "-1d"})), true),
            (&sys, Some(nested), true),
            (&sys, since(json!({"_fn": "now", "offset": "-7d"})), true),
            // No rule holds for the server itself, and a fixed moment stands still: these are cached as before.
            (&sys, None, false),
            (&sys, since(json!("2026-01-01T00:00:00Z")), false),
        ] {
            let before = events(&env, who, filter.clone()).await;
            moment += 1;
            plant(&env, &[moment]).await;
            let after = events(&env, who, filter.clone()).await;
            assert_eq!(after - before, usize::from(fresh), "{filter:?}");
        }
        // One item under the public rule: it is read again too, so it is gone the moment its day is over.
        let key: i64 = sqlx::query_scalar("SELECT id FROM articles WHERE title = 'event' LIMIT 1")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        let items = &env.services.items;
        let q = Query::default();
        let one = items.get("articles", Key::Number(key), &q, &anon).await;
        assert!(one.is_ok(), "{one:?}");
        sqlx::query("UPDATE articles SET starts_at = '2020-01-01' WHERE id = $1")
            .bind(key)
            .execute(&env.db.pool)
            .await
            .unwrap();
        let over = items.get("articles", Key::Number(key), &q, &anon).await;
        assert_eq!(over.unwrap_err().status(), 404);
    })
    .await;
}

// Issue #1128. The closest test is `repeat_reads_hit_and_writes_invalidate`, whose administrator reads every row whatever it holds.
/// A read cached for a caller who holds the grants of a base is never the answer to one who does not (and the other way round), also
/// between two writes: a request that is still running when a base changes may save its answer after the cache was emptied.
#[tokio::test]
async fn a_cached_read_is_not_shared_between_callers_who_hold_different_roles() {
    with_env(true, |env| async move {
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let based = Caller {
            held: vec![EDITOR_ROLE_ID.into()],
            ..author.clone()
        };
        for (who, rows) in [(&based, 6), (&author, 4), (&based, 6)] {
            let (items, all) = (&env.services.items, Query::default());
            let (read, _) = items.list("articles", &all, who).await.unwrap();
            assert_eq!(read.as_array().map(Vec::len), Some(rows), "{:?}", who.held);
        }
    })
    .await;
}
