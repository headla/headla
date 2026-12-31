//! The large suite (issue #525, `bench/run-large.sh`): the same server and data model as the suite of issue #126, filled with two
//! million posts (with their authors and teams, and indexes on `status` and `views` and on `author`), then the lists, counts,
//! deep pages, the admin's content list (its requests, and the page in a browser) and an export of 100,000 rows, against
//! `bench/large-budgets.json`.

mod export;
mod page;
mod scenarios;

use super::http::Api;
use super::{number, runs, seed, Measured};
use serde_json::json;
use std::time::Instant;

/// The statements after the fill: the visibility map and the statistics, as autovacuum would leave a table of this size.
fn settle(schema: &str) -> Vec<String> {
    ["bench_posts", "bench_authors"]
        .iter()
        .map(|t| format!("VACUUM (ANALYZE) \"{schema}\".{t}"))
        .collect()
}

/// Run `statements` on the database of the run.
async fn run_sql(database_url: &str, statements: Vec<String>) -> Result<(), String> {
    let pool = sqlx::PgPool::connect(database_url)
        .await
        .map_err(|e| e.to_string())?;
    for s in statements {
        sqlx::query(sqlx::AssertSqlSafe(s))
            .execute(&pool)
            .await
            .map_err(|e| e.to_string())?;
    }
    pool.close().await;
    Ok(())
}

/// The data set: two million posts, settled, with the indexes made through the API; the seconds it took (no budget).
async fn data_set(
    api: &Api,
    (database_url, schema): (&str, &str),
    posts: u64,
) -> Result<Measured, String> {
    let began = Instant::now();
    seed::seed(api, (database_url, schema), posts).await?;
    run_sql(database_url, settle(schema)).await?;
    seed::index_the_list(api).await?;
    let author = json!({"schema": {"is_indexed": true}});
    let a = api
        .call("PATCH", "/fields/bench_posts/author", Some(&author))
        .await;
    if !a.ok() {
        return Err(format!(
            "indexing the author gave {} {}",
            a.status,
            String::from_utf8_lossy(&a.bytes)
        ));
    }
    let label = format!("Filling {posts} posts, settling and indexing them");
    Ok(number(
        "large_seed_s",
        &label,
        "s",
        began.elapsed().as_secs_f64(),
    ))
}

/// Everything the large suite measures, on a started server.
pub(super) async fn measure(
    api: &Api,
    pid: u32,
    (database_url, schema): (&str, &str),
    (posts, shape): (u64, (usize, f64)),
) -> Result<Vec<Measured>, String> {
    eprintln!("filling the large data set ({posts} posts)...");
    let mut all = vec![data_set(api, (database_url, schema), posts).await?];
    for s in scenarios::all() {
        all.extend(runs::one(api, s, shape).await?.0);
    }
    eprintln!("exporting {} rows three times...", export::ROWS);
    all.extend(export::measure(api, pid).await?);
    eprintln!("opening the admin's content list three times...");
    all.extend(page::measure(&api.base).await?);
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_vacuumed_and_analysed_in_the_schema_of_the_run() {
        let s = settle("headla_bench_7");
        assert_eq!(s.len(), 2);
        assert!(
            s.iter()
                .all(|q| q.starts_with("VACUUM (ANALYZE) \"headla_bench_7\".")),
            "{s:?}"
        );
    }

    /// The enforcement of the issue: every budget of the large suite names a number it measures, and the release script runs it.
    #[test]
    fn every_large_budget_is_measured_and_the_release_runs_the_suite() {
        let root = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text =
            std::fs::read_to_string(root.join("bench/large-budgets.json")).unwrap_or_default();
        let budgets = super::super::budget::parse(&text).unwrap_or_default();
        // Every number the suite reports: a p95 of each scenario and the numbers of the export.
        let mut measured: Vec<String> = scenarios::all()
            .iter()
            .map(|s| format!("{}_p95_ms", s.name))
            .collect();
        measured.extend(export::NUMBERS.iter().map(|n| n.to_string()));
        measured.push(page::NUMBER.to_string());
        // The budgets the issue lists, each by its full name.
        let listed = [
            "large_list_p95_ms",
            "large_count_p95_ms",
            "large_estimate_p95_ms",
            "large_deep_p95_ms",
            "large_admin_list_p95_ms",
            "large_admin_page_ms",
            "large_export_ms",
            "large_export_rss_mb",
        ];
        for id in listed {
            assert!(budgets.contains_key(id), "{id} has no budget");
            assert!(measured.iter().any(|m| m == id), "{id} is not reported");
        }
        let mut ids: Vec<&str> = budgets.keys().map(String::as_str).collect();
        ids.sort_unstable();
        let mut want = listed.to_vec();
        want.sort_unstable();
        assert_eq!(
            ids, want,
            "a budget the suite does not report, or one missing"
        );
        let release = std::fs::read_to_string(root.join(".github/scripts/release-baseline.sh"))
            .unwrap_or_default();
        assert!(
            release.contains("bench/run.sh") && release.contains("bench/run-large.sh"),
            "{release}"
        );
    }
}
