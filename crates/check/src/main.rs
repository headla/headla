//! `headla-check`: Headla's self-test and screenshots, kept out of the
//! production binary. Starts Headla in-process (a throw-away PostgreSQL schema
//! and Redis key prefix, removed afterwards) or runs against a URL, and drives
//! the web admin in headless Chromium.
//!
//! ```text
//! headla-check self-test.json                      full self-test, in-process (minutes; side by side when the cores allow)
//! headla-check --full-self-test self-test.json     the same
//! headla-check --shards 4 self-test.json          the same in four shards side by side, the most there are (the default follows the cores)
//! headla-check --only table,user self-test.json   the full self-test with these steps only
//! headla-check --self-test core-loop.json          the core loop only: move, act, hud (seconds)
//! headla-check --url http://127.0.0.1:8800 out.json  against a running server
//! headla-check --screenshot admin.png              picture of the web admin
//! headla-check --screenshots DIR                   every page, light and dark, desktop, tablet and phone
//! headla-check --phone                             measure every screen at 390 px and 768 px, print the problems
//! headla-check --bench bench.json                  the benchmark suite against bench/budgets.json (bench/run.sh builds and runs it)
//! headla-check --compare DIR DIR                   screenshot folders: equal, or what differs
//! ```

mod axe;
mod batch;
mod batch_providers;
mod batch_webhooks;
mod bench;
mod clean;
mod compare;
mod driver;
mod env;
mod fake_store;
mod masks;
mod must_measure;
mod password;
mod plan;
mod program;
mod report;
mod restore;
mod runner;
mod screenshot;
mod shards;
mod shots;
mod steps;
mod target;
mod wait;
mod webkit;

use runner::Mode;
use shards::Pick;
use std::path::PathBuf;

/// What a command line asks for.
type Asked = (Mode, Option<String>, Pick);

fn parse(args: Vec<String>) -> Result<(Mode, Option<String>), String> {
    let mut url = None;
    let mut mode = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--url" => url = Some(it.next().ok_or("--url needs an address")?),
            "--screenshot" => {
                mode = Some(Mode::Screenshot(
                    it.next().unwrap_or_else(|| "screenshot.png".into()).into(),
                ))
            }
            "--gallery-shots" => {
                mode = Some(Mode::Gallery(
                    it.next().unwrap_or_else(|| "gallery".into()).into(),
                ))
            }
            "--screenshots" => {
                mode = Some(Mode::Batch(
                    it.next().unwrap_or_else(|| "screenshots".into()).into(),
                ))
            }
            "--phone" => mode = Some(Mode::Phone),
            "--bench" => {
                mode = Some(Mode::Bench(
                    it.next().unwrap_or_else(|| "bench.json".into()).into(),
                ))
            }
            "--compare" => {
                let first = it.next().ok_or("--compare needs two folders")?;
                let second = it.next().ok_or("--compare needs two folders")?;
                mode = Some(Mode::Compare(first.into(), second.into()))
            }
            "--self-test" => {
                mode = Some(Mode::CoreLoop(
                    it.next().unwrap_or_else(|| "self-test.json".into()).into(),
                ))
            }
            "--full-self-test" => {
                mode = Some(Mode::SelfTest(
                    it.next().unwrap_or_else(|| "self-test.json".into()).into(),
                ))
            }
            "-h" | "--help" => return Err(String::new()),
            other if !other.starts_with('-') => mode = Some(Mode::SelfTest(PathBuf::from(other))),
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok((mode.unwrap_or(Mode::SelfTest("self-test.json".into())), url))
}

/// The whole command line: the mode, the address of `--url`, and which steps run in how many shards.
fn command(mut args: Vec<String>, cores: usize) -> Result<Asked, String> {
    let option = shards::OPTIONS
        .iter()
        .find(|o| args.iter().any(|a| a == *o));
    let pick = Pick::take(&mut args, cores)?;
    let (mode, url) = parse(args)?;
    if let (Some(option), false) = (option, matches!(mode, Mode::SelfTest(_))) {
        return Err(format!("{option} is an option of the full self-test alone"));
    }
    Ok((mode, url, pick))
}

fn main() {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let (mode, url, pick) = match command(std::env::args().skip(1).collect(), cores) {
        Ok(p) => p,
        Err(e) => {
            eprintln!(
                "{e}\nusage: headla-check [--url URL] [--shards N | --only STEP,STEP] [--full-self-test] F.json | --self-test F.json | --screenshot F.png | --screenshots DIR | --compare DIR DIR"
            );
            std::process::exit(2);
        }
    };
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("could not start the async runtime: {e}");
            std::process::exit(1);
        }
    };
    let code = rt.block_on(runner::run(mode, url, pick));
    drop(rt);
    std::process::exit(code);
}

#[cfg(test)]
mod main_tests;
