//! What a list read does with the answer the cache holds (issue #1088): one this version can read is served, and one it cannot read
//! (written before an upgrade) is a miss, never a refusal of the request.
//!
//! The closest test is `repeat_reads_hit_and_writes_invalidate` (`crates/services/tests/cache.rs`). It cannot be extended: it sees the
//! services from outside, where the key of a cache entry is private, and this test has to write an entry under that key.

use super::fixture_tests::articles_and_authors;
use crate::items::ItemService;
use crate::shared::context::Context;
use crate::testing::services;
use headla_cache::{Cache, CACHE_TTL_SECS};
use headla_core::*;
use headla_testkit::cache_prefix::with_cache_prefix;
use serde_json::{json, Value};
use std::sync::Arc;

/// The item service over fakes that hold one article, "from the database", with the live cache `up`.
fn reads_through(up: Arc<Cache>) -> ItemService {
    let (s, fakes) = services(Snapshot {
        collections: articles_and_authors("email"),
        ..Default::default()
    });
    let item = json!({"id": 1, "title": "from the database"});
    let row = item.as_object().cloned().unwrap();
    let mut rows = fakes.items.rows.lock().unwrap();
    rows.push(("articles".into(), Key::Number(1), row));
    let c = &s.items.ctx;
    let ctx = Context::new(
        c.snapshots.clone(),
        up,
        c.events.clone(),
        c.outbox.clone(),
        c.public_url.clone(),
        c.breach.clone(),
    );
    ItemService::new(Arc::new(ctx), s.items.items.clone())
}

#[tokio::test]
async fn a_cached_next_that_cannot_be_read_is_a_miss_and_the_list_is_read_again() {
    with_cache_prefix("list1088", |up| async move {
        assert!(up.is_up().await, "this test needs Redis (REDIS_URL)");
        let (items, sys) = (reads_through(up.clone()), Caller::system(None));
        let q = Query {
            after: Some(Cursor::Start),
            fields: vec!["title".into()],
            ..Query::default()
        };
        let key = items.cache_key("items", "articles", "", &q, &sys).await;
        let key = key.unwrap();
        let cached = |next: Value| json!([[{"title": "from the cache"}], {}, next]).to_string();
        let good = Cursor::encode(&[json!(1)]);
        let too_long = "5b".repeat(MAX_CURSOR);
        for (next, title) in [
            (json!(good), "from the cache"),
            (Value::Null, "from the cache"),
            (json!(too_long), "from the database"),
            (json!("no cursor"), "from the database"),
            (json!(7), "from the database"),
        ] {
            up.set(&key, &cached(next.clone()), CACHE_TTL_SECS).await;
            // Twice: a miss puts the list it read in the place of the entry, so the second read is served from the cache.
            for _ in 0..2 {
                let listed = items.list_page("articles", &q, &sys).await.unwrap();
                assert_eq!(listed.data, json!([{"title": title}]), "{next}");
                let served = listed.next.map(|n| n.to_string());
                let want = next.as_str().filter(|_| title == "from the cache");
                assert_eq!(served.as_deref(), want, "{next}");
            }
            let kept = up.get(&key).await.unwrap();
            assert!(kept.contains(title), "{next}: {kept}");
        }
    })
    .await;
}
