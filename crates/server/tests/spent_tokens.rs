//! Refresh tokens no session holds any more are still known for an idle timeout (issue #853), so the renewal limit does not count
//! them: a token two renewals old is a replaced one, and both tokens of a removed session are ended ones.
//!
//! Closest test: `renewing_an_idle_session_removes_it_and_its_replaced_token_gives_nothing` in session_renewal.rs, which drives the
//! same repository on one renewal. It cannot be extended: that file is at the 300-line limit, and this check needs two renewals,
//! a removal and an aged record of its own.

mod common;

use common::{sign_in, Services};
use headla_db::{Attempt, Renew, Spent};
use headla_testkit::{with_env, EDITOR_PW};
use std::sync::Arc;

const DAY: f64 = 24.0 * 3600.0;

/// The editor signed in from `curl/8`, and the session renewed twice: the digest of the first token.
async fn renewed_twice(env: &headla_testkit::Env) -> String {
    let s: Services = Arc::new(env.offline_services());
    sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
    let sql = "SELECT token_hash FROM headla_sessions WHERE user_agent = 'curl/8'";
    let first: String = sqlx::query_scalar(sql)
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
    let sql = "SELECT token_version::int8 FROM headla_users WHERE email = 'editor@example.com'";
    let version: i64 = sqlx::query_scalar(sql)
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
    for (old, new) in [(first.as_str(), "second-853"), ("second-853", "third-853")] {
        let renew = Renew {
            old_hash: old,
            new_hash: new,
            ttl_secs: DAY,
            idle_secs: DAY,
            grace_secs: 20.0,
            version,
        };
        let renewed = env.repos.sessions.renew(renew).await.unwrap();
        assert!(matches!(renewed, Attempt::Done(_)), "{renewed:?}");
    }
    first
}

#[tokio::test]
async fn tokens_no_session_holds_are_known_as_replaced_or_ended_for_the_idle_timeout() {
    with_env(true, |env| async move {
        let first = renewed_twice(&env).await;
        let (pool, sessions) = (&env.db.pool, &env.repos.sessions);
        let spent = |hash: &'static str| sessions.spent(hash, DAY);
        assert_eq!(
            sessions.spent(&first, DAY).await.unwrap(),
            Some(Spent::Replaced),
            "two renewals old"
        );
        assert_eq!(
            spent("second-853").await.unwrap(),
            Some(Spent::Replaced),
            "the last replaced"
        );
        assert_eq!(
            spent("third-853").await.unwrap(),
            None,
            "the current token is not spent"
        );
        assert_eq!(spent("never-853").await.unwrap(), None, "a guess");
        assert!(sessions.delete("third-853").await.unwrap());
        assert_eq!(
            spent("third-853").await.unwrap(),
            Some(Spent::Ended),
            "a removed session"
        );
        assert_eq!(
            spent("second-853").await.unwrap(),
            Some(Spent::Ended),
            "its replaced token"
        );
        assert_eq!(
            sessions.spent(&first, DAY).await.unwrap(),
            Some(Spent::Replaced),
            "kept as it was"
        );
        // After the idle timeout a spent token is a guess again.
        let aged = "UPDATE headla_spent_tokens SET spent_at = now() - interval '25 hours'";
        sqlx::query(aged).execute(pool).await.unwrap();
        assert_eq!(
            spent("third-853").await.unwrap(),
            None,
            "past the idle timeout"
        );
        assert_eq!(
            sessions.spent("third-853", 2.0 * DAY).await.unwrap(),
            Some(Spent::Ended)
        );
    })
    .await;
}
