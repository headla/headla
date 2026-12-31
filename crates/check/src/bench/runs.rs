//! The scenarios under load (issue #126, #222): each one's numbers, the list run before and after the index, and the memory peak.

use super::http::Api;
use super::process::Peak;
use super::{load, scenarios, seed, stats};
use super::{number, Measured};

/// The numbers of one scenario: three percentiles and the throughput.
fn of_scenario(name: &str, s: &stats::Summary) -> Vec<Measured> {
    vec![
        number(
            &format!("{name}_p50_ms"),
            &format!("{name} p50"),
            "ms",
            s.p50_ms,
        ),
        number(
            &format!("{name}_p95_ms"),
            &format!("{name} p95"),
            "ms",
            s.p95_ms,
        ),
        number(
            &format!("{name}_p99_ms"),
            &format!("{name} p99"),
            "ms",
            s.p99_ms,
        ),
        number(
            &format!("{name}_rps"),
            &format!("{name} throughput"),
            "req/s",
            s.rps,
        ),
    ]
}

/// One scenario under load: its numbers and its 95th percentile. A scenario whose requests fail is a failure.
pub(super) async fn one(
    api: &Api,
    s: scenarios::Scenario,
    shape: (usize, f64),
) -> Result<(Vec<Measured>, f64), String> {
    let name = s.name;
    let summary = load::run(api, s, shape).await;
    eprintln!(
        "  {name}: p95 {:.1} ms, {:.0} requests a second, {} failed",
        summary.p95_ms, summary.rps, summary.errors
    );
    let total = summary.count + summary.errors;
    if summary.count == 0 || summary.errors * 100 > total {
        return Err(format!(
            "{name}: {} of {total} requests failed",
            summary.errors
        ));
    }
    Ok((of_scenario(name, &summary), summary.p95_ms))
}

/// How much of the time of the list without an index the list with one takes (0.1: a tenth). Lower is better, like every number.
pub fn index_ratio(scan_p95_ms: f64, indexed_p95_ms: f64) -> f64 {
    indexed_p95_ms / scan_p95_ms.max(f64::MIN_POSITIVE)
}

/// Every scenario under load; the numbers and the memory peak (as a number too). The list runs first without an index, then the
/// index is made (issue #222) and every scenario runs, the list among them.
pub(super) async fn under_load(
    api: &Api,
    pid: u32,
    data: scenarios::Data,
    shape: (usize, f64),
) -> Result<Vec<Measured>, String> {
    let peak = Peak::watch(pid);
    let mut out = vec![];
    let result = async {
        let (scan, scan_p95) = one(api, scenarios::scan(), shape).await?;
        out.extend(scan);
        eprintln!("  making the index on status and views...");
        seed::index_the_list(api).await?;
        let mut list_p95 = scan_p95;
        for s in scenarios::all(data) {
            let is_list = s.name == "list";
            let (numbers, p95) = one(api, s, shape).await?;
            if is_list {
                list_p95 = p95;
            }
            out.extend(numbers);
        }
        out.push(number(
            "list_index_ratio",
            "List with the index, as a share of the list without it",
            "x",
            index_ratio(scan_p95, list_p95),
        ));
        Ok::<(), String>(())
    }
    .await;
    let rss = peak.finish() as f64 / 1024.0;
    result?;
    out.push(number(
        "load_rss_mb",
        "Memory at the peak of the load (RSS)",
        "MB",
        rss,
    ));
    Ok(out)
}
