//! The counters and locks of `counters.rs` on the test Redis (`REDIS_URL`), issue #749: the exact counts, the lock and what
//! renew, count down and unlock change in the store; and the epoch of a counter, so a late count down of an attempt from
//! before the counter started again changes nothing (issue #831). And what clearing a prefix removes (issue #501).
//!
//! Closest test: `without_redis_every_call_gives_none` in `src/counters.rs`, which has no Redis at all. These steps need the
//! stored counter and lock, and only a file under `tests/` may read `REDIS_URL` (the layer rule on the environment).

use headla_cache::{Cache, Counted, DEFAULT_REDIS_URL};

/// The lock of an answer of `count_attempt` (its epoch left out).
fn lock(answer: Option<Result<Counted, u64>>) -> Option<Result<u64, u64>> {
    answer.map(|r| r.map(|counted| counted.lock))
}

fn redis_url() -> String {
    std::env::var("REDIS_URL").unwrap_or_else(|_| DEFAULT_REDIS_URL.into())
}

/// A cache on the test Redis, with keys no other test run uses.
async fn live(test: &str) -> Cache {
    let c = Cache::new(
        &redis_url(),
        &format!("headla:t:{}:{test}:", std::process::id()),
    )
    .patient();
    assert!(c.is_up().await, "this test needs Redis (REDIS_URL)");
    c
}

/// Seconds left on the counter `name` of `c` (-2: no such counter), read straight from Redis.
async fn ttl(c: &Cache, name: &str) -> i64 {
    let Ok(client) = redis::Client::open(redis_url()) else {
        return -3;
    };
    let Ok(mut conn) = client.get_multiplexed_async_connection().await else {
        return -3;
    };
    let mut t = redis::cmd("TTL");
    t.arg(format!("{}limit:{name}", c.prefix));
    t.query_async(&mut conn).await.unwrap_or(-3)
}

#[tokio::test]
async fn an_attempt_counts_locks_at_its_step_and_unlock_lifts_only_the_lock() {
    let c = live("attempt").await;
    let ladder = [2, 4];
    assert_eq!(
        lock(c.count_attempt("n", 60, 3, &ladder).await),
        Some(Ok(0))
    );
    assert_eq!(
        lock(c.count_attempt("n", 60, 3, &ladder).await),
        Some(Ok(0))
    );
    assert_eq!(
        lock(c.count_attempt("n", 60, 3, &ladder).await),
        Some(Ok(2)),
        "the third locks"
    );
    let refused = lock(c.count_attempt("n", 60, 3, &ladder).await);
    assert!(matches!(refused, Some(Err(1..=2))), "{refused:?}");
    assert!(matches!(c.lock_left("n").await, Some(1..=2)));
    assert_eq!(c.unlock("n").await, Some(()));
    assert_eq!(c.lock_left("n").await, Some(0), "the lock is gone");
    // The refused attempt counted nothing: this is the fourth, on the last step of the ladder.
    assert_eq!(
        lock(c.count_attempt("n", 60, 3, &ladder).await),
        Some(Ok(4))
    );
    assert_eq!(c.unlock("n").await, Some(()));
    // The older steps share the same counter and lock: count_up adds to it, lock_for sets the lock.
    assert_eq!(c.count_up("n", 60).await, Some(5));
    assert_eq!(c.lock_for("n", 5).await, Some(()));
    assert!(matches!(c.lock_left("n").await, Some(4..=5)));
    assert_eq!(c.forget("n").await, Some(()));
    assert_eq!(c.lock_left("n").await, Some(0), "forgotten");
    assert_eq!(ttl(&c, "epoch:n").await, -2, "the epoch is forgotten too");
}

#[tokio::test]
async fn renew_keeps_the_counter_longer_and_count_down_removes_it_at_zero() {
    let c = live("renew").await;
    let epoch = match c.count_attempt("n", 60, 9, &[]).await {
        Some(Ok(counted)) => counted.epoch,
        other => panic!("{other:?}"),
    };
    assert!(epoch > 0, "a new counter gets an epoch");
    let second = c.count_attempt("n", 600, 9, &[]).await;
    assert_eq!(
        second,
        Some(Ok(Counted { lock: 0, epoch })),
        "same counter, same epoch"
    );
    assert!(
        (55..=60).contains(&ttl(&c, "n").await),
        "an attempt keeps the first lifetime"
    );
    assert_eq!(c.renew("n", 500).await, Some(()));
    assert!((495..=500).contains(&ttl(&c, "n").await), "renewed");
    assert!(
        (495..=500).contains(&ttl(&c, "epoch:n").await),
        "the epoch too"
    );
    let other = c.count_down("n", epoch + 1, false).await;
    assert_eq!(other, Some(false), "another epoch changes nothing");
    assert_eq!(c.count_down("n", epoch, false).await, Some(true));
    assert!(ttl(&c, "n").await > 0, "still there with its lifetime");
    assert_eq!(c.count_down("n", epoch, false).await, Some(true));
    assert_eq!(ttl(&c, "n").await, -2, "removed at zero");
    assert_eq!(ttl(&c, "epoch:n").await, -2, "with its epoch");
    assert_eq!(
        c.renew("n", 500).await,
        Some(()),
        "no counter: nothing to renew"
    );
    assert_eq!(ttl(&c, "n").await, -2, "renew makes no counter");
    let again = c.count_attempt("n", 60, 9, &[]).await;
    assert!(
        matches!(again, Some(Ok(a)) if a.epoch != epoch),
        "{again:?}"
    );
    assert_eq!(
        c.count_down("n", epoch, false).await,
        Some(false),
        "the old epoch is over"
    );
}

/// More keys than Redis names in one answer, so the clearing has to ask again.
#[tokio::test]
async fn clearing_a_prefix_removes_all_its_keys_and_no_other() {
    let (cleared, kept) = (live("cleared").await, live("kept").await);
    let keys: Vec<String> = (0..1200)
        .map(|n| cleared.key(1, "n", &n.to_string()))
        .collect();
    for key in &keys {
        cleared.set(key, "1", 60).await;
    }
    let other = kept.key(1, "n", "0");
    kept.set(&other, "1", 60).await;
    assert_eq!(cleared.get(&keys[1199]).await.as_deref(), Some("1"));
    cleared.clear_prefix().await;
    for key in &keys {
        assert_eq!(cleared.get(key).await, None, "{key}");
    }
    assert_eq!(kept.get(&other).await.as_deref(), Some("1"));
    kept.clear_prefix().await;
}
