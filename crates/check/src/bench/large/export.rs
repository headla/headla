//! The export of the large suite (issue #525): 100,000 of the two million posts as CSV (`/export/bench_posts`), three
//! times. Measured: the time of the slowest of the three, and how much the resident memory of the server grew while they ran
//! (its peak against what it held before), which stays flat when the export is sent a batch at a time.

use super::super::http::Api;
use super::super::process::{rss_kb, Peak};
use super::super::{number, Measured};

/// The numbers the export reports, each with a budget in `bench/large-budgets.json`.
pub const NUMBERS: [&str; 2] = ["large_export_ms", "large_export_rss_mb"];

/// Rows of the exported set.
pub const ROWS: u64 = 100_000;

/// The export of `ROWS` posts from the middle of the table.
pub fn path() -> String {
    let filter = serde_json::json!({"id": {"_between": [1_000_001, 1_000_000 + ROWS]}});
    format!("/export/bench_posts?format=csv&fields=id,title,status,views,author&sort=id&filter={filter}")
}

/// The lines of a CSV answer after its header.
fn rows_of(bytes: &[u8]) -> usize {
    bytes
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .count()
        .saturating_sub(1)
}

/// Export three times; the slowest time and the growth of the memory of server `pid`.
pub async fn measure(api: &Api, pid: u32) -> Result<Vec<Measured>, String> {
    let before = rss_kb(pid).ok_or("could not read the memory of the server")?;
    let peak = Peak::watch(pid);
    let mut slowest: f64 = 0.0;
    for _ in 0..3 {
        let a = api.call("GET", &path(), None).await;
        let rows = rows_of(&a.bytes);
        if !a.ok() || rows as u64 != ROWS {
            peak.finish();
            return Err(format!(
                "the export gave {} with {rows} rows, not {ROWS}",
                a.status
            ));
        }
        slowest = slowest.max(a.ms);
    }
    let grown = peak.finish().saturating_sub(before) as f64 / 1024.0;
    Ok(vec![
        number(
            NUMBERS[0],
            "Export of 100,000 rows as CSV (slowest of 3)",
            "ms",
            slowest,
        ),
        number(
            NUMBERS[1],
            "Memory the export added to the server (RSS)",
            "MB",
            grown,
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_export_asks_for_a_hundred_thousand_rows_and_counts_the_lines_after_the_header() {
        let p = path();
        assert!(
            p.contains("1000001") && p.contains("1100000") && p.contains("format=csv"),
            "{p}"
        );
        assert_eq!(rows_of(b"id,title\r\n1,a\r\n2,b\r\n"), 2);
        assert_eq!(rows_of(b"id,title\r\n"), 0);
        assert_eq!(rows_of(b""), 0);
    }
}
