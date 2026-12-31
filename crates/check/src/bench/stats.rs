//! What a steady load gives: the latencies, as percentiles, and how many requests a second.

/// The numbers of one scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    /// Requests that were answered with a success.
    pub count: usize,
    /// Requests that failed (an error status, or no answer).
    pub errors: usize,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    /// Successful requests a second over the whole run.
    pub rps: f64,
}

/// The value at percentile `p` (0 to 100) of a sorted list, by the nearest-rank method; 0 for an empty list.
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (p / 100.0 * sorted.len() as f64).ceil().max(1.0) as usize;
    sorted[rank.min(sorted.len()) - 1]
}

/// The summary of the latencies (milliseconds) of the requests that succeeded, the number that failed, and how long the run was.
pub fn summarize(mut latencies: Vec<f64>, errors: usize, seconds: f64) -> Summary {
    latencies.sort_by(f64::total_cmp);
    Summary {
        count: latencies.len(),
        errors,
        p50_ms: percentile(&latencies, 50.0),
        p95_ms: percentile(&latencies, 95.0),
        p99_ms: percentile(&latencies, 99.0),
        max_ms: latencies.last().copied().unwrap_or(0.0),
        rps: if seconds > 0.0 {
            latencies.len() as f64 / seconds
        } else {
            0.0
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_are_nearest_rank() {
        let hundred: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(percentile(&hundred, 50.0), 50.0);
        assert_eq!(percentile(&hundred, 95.0), 95.0);
        assert_eq!(percentile(&hundred, 99.0), 99.0);
        assert_eq!(percentile(&hundred, 100.0), 100.0);
        assert_eq!(percentile(&[7.0], 99.0), 7.0);
        assert_eq!(percentile(&[], 50.0), 0.0);
        assert_eq!(percentile(&[1.0, 2.0, 3.0, 4.0], 50.0), 2.0);
    }

    #[test]
    fn a_summary_sorts_counts_and_divides_by_the_time() {
        let s = summarize(vec![30.0, 10.0, 20.0, 40.0], 2, 2.0);
        assert_eq!((s.count, s.errors), (4, 2));
        assert_eq!((s.p50_ms, s.max_ms), (20.0, 40.0));
        assert_eq!(s.rps, 2.0);
        let none = summarize(vec![], 3, 0.0);
        assert_eq!((none.count, none.rps, none.p95_ms), (0, 0.0, 0.0));
    }
}
