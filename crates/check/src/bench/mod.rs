//! `headla-check --bench`: the benchmark suite (issue #126). It measures what a user feels: the latency of the API at the 50th, 95th and
//! 99th percentile under a steady load of a few clients, the requests a second, the memory of the server process at rest and at the
//! peak of the load, how long it takes to answer after it starts, the size of its binary, what random and time-ordered keys cost to insert and index, and what the admin costs a visitor (the
//! bytes, compressed, and the first paint of a cold browser). The server is a process of its own (`headla serve`, a release build),
//! on a throw-away PostgreSQL schema filled with a hundred thousand posts (two million in the large suite, `large`). The numbers are checked against `bench/budgets.json`: more than
//! 10 % over a budget fails the run. `bench/run.sh` builds and runs it one at a time, under `nice`, the way every heavy job here runs.

mod admin;
mod budget;
pub(crate) mod http;
mod keys;
mod large;
mod load;
mod process;
mod report;
mod runs;
mod scenarios;
mod seed;
mod stats;

use budget::{failed, judge, Measured};
use http::Api;
use process::{binary, rss_kb, Server};
use report::Setup;
use runs::under_load;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// A number from the environment, or `default`.
fn env_number<T: std::str::FromStr>(name: &str, default: T) -> T {
    crate::env::get(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Is this the large suite (issue #525, `HEADLA_BENCH_SUITE=large`, which `bench/run-large.sh` sets)?
fn large_suite() -> bool {
    crate::env::get("HEADLA_BENCH_SUITE").is_ok_and(|s| s == "large")
}

/// Where the budgets are: `HEADLA_BENCH_BUDGETS`, else `bench/budgets.json` (`bench/large-budgets.json` for the large suite) from the
/// folder it is run in or the repository root.
fn budgets_file() -> PathBuf {
    if let Ok(p) = crate::env::get("HEADLA_BENCH_BUDGETS") {
        return PathBuf::from(p);
    }
    let name = if large_suite() {
        "large-budgets.json"
    } else {
        "budgets.json"
    };
    let here = PathBuf::from("bench").join(name);
    if here.is_file() {
        here
    } else {
        headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
            .join("../../bench")
            .join(name)
    }
}

fn number(id: &str, label: &str, unit: &'static str, value: f64) -> Measured {
    Measured {
        id: id.into(),
        label: label.into(),
        unit,
        value,
    }
}

/// Remove the schema of the run and its jobs.
async fn clean(database_url: &str, schema: &str) {
    let Ok(pool) = sqlx::PgPool::connect(database_url).await else {
        return;
    };
    let queue = headla::libs::core::queue_name(Some(schema));
    let _ = sqlx::query("DELETE FROM apalis.jobs WHERE job_type = $1")
        .bind(queue)
        .execute(&pool)
        .await;
    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA IF EXISTS \"{schema}\" CASCADE"
    )))
    .execute(&pool)
    .await;
    pool.close().await;
}

/// The server's own numbers: binary size, start-up, and memory at rest.
async fn at_rest(
    server: &mut Server,
    binary: &std::path::Path,
    begun: Instant,
) -> Result<Vec<Measured>, String> {
    let startup = server
        .ready(Duration::from_secs(60))
        .await
        .map(|_| begun.elapsed())?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let rss = rss_kb(server.pid()).ok_or("could not read the memory of the server")?;
    let bytes = std::fs::metadata(binary)
        .map(|m| m.len())
        .map_err(|e| e.to_string())?;
    Ok(vec![
        number(
            "binary_mb",
            "Server binary",
            "MB",
            bytes as f64 / 1_048_576.0,
        ),
        number(
            "startup_ms",
            "Start-up until the first answer",
            "ms",
            startup.as_secs_f64() * 1000.0,
        ),
        number(
            "idle_rss_mb",
            "Memory at rest (RSS)",
            "MB",
            rss as f64 / 1024.0,
        ),
    ])
}

/// Everything that needs the server up: its numbers, the data set, the load and the admin.
async fn measure(
    server: &mut Server,
    (binary, begun): (&std::path::Path, Instant),
    (database_url, schema): (&str, &str),
    setup: &Setup,
    notes: &mut Vec<String>,
) -> Result<Vec<Measured>, String> {
    if large_suite() {
        server.ready(Duration::from_secs(60)).await?;
        let api = Api::new(&server.base())
            .sign_in("admin@example.com", crate::password::demo())
            .await?;
        let shape = (setup.workers, setup.seconds);
        return large::measure(
            &api,
            server.pid(),
            (database_url, schema),
            (setup.posts, shape),
        )
        .await;
    }
    let mut all = at_rest(server, binary, begun).await?;
    let api = Api::new(&server.base())
        .sign_in("admin@example.com", crate::password::demo())
        .await?;
    eprintln!("filling the data set ({} posts)...", setup.posts);
    let data = seed::seed(&api, (database_url, schema), setup.posts).await?;
    eprintln!(
        "under load ({} clients, {} s each)...",
        setup.workers, setup.seconds
    );
    all.extend(under_load(&api, server.pid(), data, (setup.workers, setup.seconds)).await?);
    // After the load, so the writes of these inserts (and the vacuum after them) slow no scenario.
    eprintln!(
        "inserting {} rows with random and with time-ordered keys...",
        setup.posts
    );
    all.extend(keys::measure(&api, (database_url, schema), setup.posts).await?);
    all.extend(admin::sizes(&api).await?);
    match admin::paint(&server.base()).await {
        Ok(p) => all.extend(p),
        Err(e) => notes.push(format!(
            "the first paint of the admin was not measured: {e}"
        )),
    }
    Ok(all)
}

/// What a run needs before it starts: the budgets, the binary, and how it is set up.
fn prepare() -> Result<(std::collections::BTreeMap<String, f64>, PathBuf, Setup), String> {
    let text = std::fs::read_to_string(budgets_file()).map_err(|e| format!("budgets: {e}"))?;
    let budgets = budget::parse(&text).map_err(|e| format!("budgets: {e}"))?;
    let (path, release) = binary()?;
    let setup = Setup {
        posts: env_number(
            "HEADLA_BENCH_ITEMS",
            if large_suite() { 2_000_000 } else { 100_000 },
        ),
        workers: env_number("HEADLA_BENCH_CONCURRENCY", 8),
        seconds: env_number("HEADLA_BENCH_SECONDS", 5.0),
        release,
    };
    Ok((budgets, path, setup))
}

/// Print the table and the notes, write the JSON, and say whether the run is inside its budgets.
fn finish(out: Option<PathBuf>, setup: &Setup, lines: &[budget::Line], notes: &[String]) -> i32 {
    println!("{}", report::table(lines));
    notes.iter().for_each(|n| println!("note: {n}"));
    if let Some(path) = out {
        let json =
            serde_json::to_string_pretty(&report::json_of(setup, lines, notes)).unwrap_or_default();
        if let Err(e) = std::fs::write(&path, json) {
            eprintln!("could not write {}: {e}", path.display());
        }
    }
    if failed(lines) {
        eprintln!(
            "a number is more than 10 % over its budget ({})",
            budgets_file().display()
        );
        return 1;
    }
    0
}

/// Run the suite on the database at `database_url`; the exit code is 0 when every number is inside its budget (and the margin).
pub async fn run(out: Option<PathBuf>, database_url: &str) -> i32 {
    let (budgets, path, setup) = match prepare() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut notes = vec![];
    if !setup.release {
        notes.push(
            "a debug build was measured: the numbers are not comparable with the budgets"
                .to_string(),
        );
    }
    let begun = Instant::now();
    let schema = format!("headla_bench_{}", std::process::id());
    let mut server = match Server::start(&path, &schema, crate::password::demo()) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let measured = measure(
        &mut server,
        (&path, begun),
        (database_url, &schema),
        &setup,
        &mut notes,
    )
    .await;
    server.stop();
    clean(database_url, &schema).await;
    match measured {
        Ok(m) => finish(out, &setup, &judge(&budgets, &m), &notes),
        Err(e) => {
            eprintln!("benchmark failed: {e}");
            1
        }
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod run_tests;
