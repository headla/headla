//! Waiting for a removed access to be gone (issue #1651). Remove access takes the grant away first and the row rule after it, and the
//! cell already says "no" in between, so a step that reads both the moment the cell turns to "no" may still find the rule.
//!
//! The closest helper is `roles_keys::stored`, which reads once; this one asks again until both are gone, or the time is up.

use super::roles_keys::try_stored;
use crate::target::Target;
use serde_json::Value;
use std::future::Future;
use std::time::{Duration, Instant};

/// How long the server has to take the rule away after the grant.
const LIMIT: Duration = Duration::from_secs(20);
const PAUSE: Duration = Duration::from_millis(100);

/// The grant and the rule of the role's edit of articles once both are gone; what they still are when the time is up.
pub(super) async fn gone(t: &Target, token: &str, role: &str) -> (Value, Value) {
    gone_with(|| try_stored(t, token, role)).await
}

/// `until_gone` with the real limit and pause.
async fn gone_with<F, Fut>(read: F) -> (Value, Value)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(Value, Value), String>>,
{
    until_gone(LIMIT, PAUSE, read).await
}

/// Read again and again until a read gives two nulls or `limit` has passed. A read that failed (`Err`) never counts as
/// "gone": it is read again, and when it is still the last one at the limit it is given back as `{"unread": reason}`.
async fn until_gone<F, Fut>(limit: Duration, pause: Duration, mut read: F) -> (Value, Value)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(Value, Value), String>>,
{
    let start = Instant::now();
    loop {
        let got = read().await;
        if let Ok((grant, rule)) = &got {
            if grant.is_null() && rule.is_null() {
                return (grant.clone(), rule.clone());
            }
        }
        if start.elapsed() >= limit {
            return got.unwrap_or_else(|why| (serde_json::json!({ "unread": why }), Value::Null));
        }
        tokio::time::sleep(pause).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::Cell;

    fn read(grant: Value, rule: Value) -> Result<(Value, Value), String> {
        Ok((grant, rule))
    }

    /// The rule goes a moment after the grant: the reads that still show it are not the answer.
    #[tokio::test]
    async fn waits_for_a_rule_that_goes_a_moment_after_the_grant() {
        let reads = Cell::new(0);
        let got = until_gone(Duration::from_secs(5), Duration::from_millis(1), || {
            reads.set(reads.get() + 1);
            let rule = if reads.get() < 4 { json!({"id": "r"}) } else { Value::Null };
            async move { read(Value::Null, rule) }
        })
        .await;
        assert_eq!(got, (Value::Null, Value::Null));
        assert_eq!(reads.get(), 4);
    }

    /// A rule that is never removed is still reported, after the time limit, so the step fails on it.
    #[tokio::test]
    async fn gives_the_rule_back_when_it_never_goes() {
        let got = until_gone(Duration::from_millis(50), Duration::from_millis(1), || async {
            read(Value::Null, json!({"id": "r"}))
        })
        .await;
        assert_eq!(got, (Value::Null, json!({"id": "r"})));
    }

    /// A first read that is already clean does not wait.
    #[tokio::test]
    async fn stops_at_once_when_both_are_gone() {
        let start = Instant::now();
        let got = until_gone(Duration::from_secs(60), Duration::from_secs(60), || async { read(Value::Null, Value::Null) }).await;
        assert_eq!(got, (Value::Null, Value::Null));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    /// A grant that stays is reported even when the rule is already null (closest test: `gives_the_rule_back_when_it_never_goes`,
    /// which holds the rule and not the grant).
    #[tokio::test]
    async fn gives_the_grant_back_when_it_stays_and_the_rule_is_gone() {
        let got = until_gone(Duration::from_millis(50), Duration::from_millis(1), || async {
            read(json!({"id": "g"}), Value::Null)
        })
        .await;
        assert_eq!(got, (json!({"id": "g"}), Value::Null));
    }

    /// A failed read (429, 5xx, dropped connection) is not "gone": the next good read decides.
    #[tokio::test]
    async fn a_failed_read_is_read_again_and_never_counts_as_gone() {
        let reads = Cell::new(0);
        let got = until_gone(Duration::from_secs(5), Duration::from_millis(1), || {
            reads.set(reads.get() + 1);
            let n = reads.get();
            async move {
                match n {
                    1 => Err("GET /policies: 503".to_string()),
                    2 => read(Value::Null, json!({"id": "r"})),
                    _ => read(Value::Null, Value::Null),
                }
            }
        })
        .await;
        assert_eq!(got, (Value::Null, Value::Null));
        assert_eq!(reads.get(), 3);
    }

    /// Reads that keep failing give an error marker back, which is not null, so the step fails on it.
    #[tokio::test]
    async fn reads_that_keep_failing_are_reported() {
        let (grant, rule) = until_gone(Duration::from_millis(50), Duration::from_millis(1), || async {
            Err("GET /policies: 503".to_string())
        })
        .await;
        assert_eq!(grant, json!({"unread": "GET /policies: 503"}));
        assert!(rule.is_null());
    }

    /// The real `LIMIT` and `PAUSE`: a rule that goes after one second is waited for (closest test:
    /// `waits_for_a_rule_that_goes_a_moment_after_the_grant`, which passes its own limit and so cannot see `LIMIT`).
    #[tokio::test]
    async fn the_real_limit_waits_for_a_rule_that_goes_after_one_second() {
        let start = Instant::now();
        let got = gone_with(|| async {
            let rule = if start.elapsed() < Duration::from_secs(1) { json!({"id": "r"}) } else { Value::Null };
            read(Value::Null, rule)
        })
        .await;
        assert_eq!(got, (Value::Null, Value::Null));
        assert!(start.elapsed() < Duration::from_secs(5), "PAUSE is too long");
    }
}
