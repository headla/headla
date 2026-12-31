//! Redis: a repeat read comes from the cache, a write clears it, and reads
//! still work with Redis unreachable.

use crate::report::Report;
use crate::target::{Request, Target};
use headla::libs::cache::Cache;
use headla::libs::core::{Caller, Query};
use headla::libs::services::Services;
use headla::Started;
use serde_json::json;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::local("cache", 550)];

const PATH: &str = "/items/articles?filter[slug][_eq]=self-test-article&fields=id,views";

/// A cached repeat read, then a PATCH that clears the cache. Returns (hits, views read back).
async fn hits_and_invalidation(t: &Target, local: &Started, fails: &mut Vec<String>) -> (u64, i64) {
    let stats = &local.services.ctx.cache.stats;
    let tok = t.login("admin@example.com", crate::password::demo()).await;
    let hits0 = stats.hits.load(Ordering::Relaxed);
    let first = t
        .call(Request::new("GET", PATH).token(tok.as_deref()))
        .await;
    let second = t
        .call(Request::new("GET", PATH).token(tok.as_deref()))
        .await;
    let hits = stats.hits.load(Ordering::Relaxed).saturating_sub(hits0);
    if hits == 0 {
        fails.push("the repeat read was not served from Redis".into());
    }
    if first.data() != second.data() {
        fails.push("the cached read differs from the first read".into());
    }
    let id = first
        .data()
        .pointer("/0/id")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let inv0 = stats.invalidations.load(Ordering::Relaxed);
    let patch = Request::new("PATCH", &format!("/items/articles/{id}"))
        .token(tok.as_deref())
        .body(json!({"views": 4321}));
    let patched = t.call(patch).await;
    let inv1 = stats.invalidations.load(Ordering::Relaxed);
    let after = t
        .call(Request::new("GET", PATH).token(tok.as_deref()))
        .await;
    let views = after
        .data()
        .pointer("/0/views")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    if patched.status != 200 || inv1 <= inv0 || views != 4321 {
        fails.push(format!(
            "a write did not clear the cache (status {}, read back {views})",
            patched.status
        ));
    }
    (hits, views)
}

/// The same services with Redis unreachable still read from PostgreSQL.
async fn offline_read(local: &Started, fails: &mut Vec<String>) {
    let cache = Arc::new(Cache::new("redis://127.0.0.1:1", "headla:offline-check:"));
    let ctx = &local.services.ctx;
    let offline = Services::new(
        local.repos.clone(),
        cache,
        b"offline-check-secret".to_vec(),
        ctx.outbox.clone(),
        ctx.public_url.clone(),
    );
    match offline
        .items
        .list("articles", &Query::default(), &Caller::system(None))
        .await
    {
        Ok((d, _)) if d.as_array().map(|a| a.len()).unwrap_or(0) == 7 => {}
        Ok((d, _)) => fails.push(format!(
            "with Redis down, read {} articles",
            d.as_array().map(|a| a.len()).unwrap_or(0)
        )),
        Err(e) => fails.push(format!("with Redis down, the read failed: {e}")),
    }
}

pub async fn check(t: &Target, local: &Started, r: &mut Report) {
    let mut fails = vec![];
    if !local.services.ctx.cache.is_up().await {
        fails.push("Redis is not reachable".to_string());
    }
    let (hits, views) = hits_and_invalidation(t, local, &mut fails).await;
    offline_read(local, &mut fails).await;
    r.record_fails("cache", &fails, format!("Redis: repeat read served from cache ({hits} hit(s)); a PATCH cleared it and the next read showed {views}; with Redis unreachable reads still came from PostgreSQL"));
}
