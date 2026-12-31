//! A steady load: a fixed number of workers, each sending one request after the other for a fixed time, the way a busy site's
//! clients do. The latency of every request is kept, so the percentiles are the real ones and not an average of averages.

use super::http::Api;
use super::scenarios::Scenario;
use super::stats::{summarize, Summary};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Requests sent before the clock starts (connections open, plans cached), not counted.
const WARM_UP: u64 = 40;

/// What one worker saw.
struct Seen {
    latencies: Vec<f64>,
    errors: usize,
}

/// One worker: send requests until `deadline`, taking request numbers from the shared counter.
async fn worker(api: Api, s: Arc<Scenario>, next: Arc<AtomicU64>, deadline: Instant) -> Seen {
    let mut seen = Seen {
        latencies: vec![],
        errors: 0,
    };
    while Instant::now() < deadline {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let (method, path, body) = (s.make)(i);
        let answer = api.call(method, &path, body.as_ref()).await;
        if answer.ok() {
            seen.latencies.push(answer.ms);
        } else {
            seen.errors += 1;
        }
    }
    seen
}

/// Run `s` with `workers` clients for `seconds`; the summary of the requests sent.
pub async fn run(api: &Api, s: Scenario, (workers, seconds): (usize, f64)) -> Summary {
    let s = Arc::new(s);
    let next = Arc::new(AtomicU64::new(0));
    let mut warm_failures = 0;
    for _ in 0..WARM_UP {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let (method, path, body) = (s.make)(i);
        if !api.call(method, &path, body.as_ref()).await.ok() {
            warm_failures += 1;
        }
    }
    // Nothing works: say so at once instead of sending failures for the whole time.
    if warm_failures == WARM_UP {
        return summarize(vec![], warm_failures as usize, 1.0);
    }
    let started = Instant::now();
    let deadline = started + Duration::from_secs_f64(seconds);
    let tasks: Vec<_> = (0..workers.max(1))
        .map(|_| tokio::spawn(worker(api.clone(), s.clone(), next.clone(), deadline)))
        .collect();
    let (mut latencies, mut errors) = (vec![], 0);
    for t in tasks {
        if let Ok(seen) = t.await {
            latencies.extend(seen.latencies);
            errors += seen.errors;
        }
    }
    summarize(latencies, errors, started.elapsed().as_secs_f64())
}
