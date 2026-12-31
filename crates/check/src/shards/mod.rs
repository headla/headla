//! The self-test in shards (issue #1062): its steps run at the same time in up to four processes of this program, each with its own server,
//! browsers, database and Redis database, and their results are joined into one report. [`split`] says which shard runs which
//! step, [`place`] where a shard runs, [`join`] how the reports become one. A shard is this program with `--only <its steps>`, so what
//! a shard does can be run again by hand.

pub mod join;
pub mod place;
pub mod split;

use crate::report::Report;
use place::Place;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::{Child, Command};

/// The options that say which steps of the full self-test run and how; no other mode has them.
pub const OPTIONS: [&str; 2] = ["--shards", "--only"];

/// The most shards a run has. The Redis databases of a run ([`place`]) are enough for sixteen.
const MOST: usize = 4;

/// The cores one shard keeps busy: a server, PostgreSQL and up to eight browsers at once.
const CORES_EACH: usize = 3;

/// Which steps of the full self-test this program runs, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// Every step, in this many shards.
    Shards(usize),
    /// These steps, in this process.
    Only(Vec<&'static str>),
}

impl Pick {
    /// Take `--shards N` and `--only a,b` out of the command line; the other options are left in `args`. Without them: as many shards as
    /// the `cores` carry, and one against a running server (`--url`), which has one database.
    pub fn take(args: &mut Vec<String>, cores: usize) -> Result<Pick, String> {
        let shards = value_of(args, "--shards")?;
        let only = value_of(args, "--only")?;
        let remote = args.iter().any(|a| a == "--url");
        match (shards, only) {
            (Some(_), Some(_)) => Err("--shards and --only do not go together".into()),
            (None, Some(list)) => {
                let asked: Vec<&str> = list.split(',').map(str::trim).collect();
                let local = crate::steps::local_only();
                if let Some(step) = asked.iter().find(|s| remote && local.contains(s)) {
                    return Err(format!(
                        "--only {step} needs the in-process server, not --url"
                    ));
                }
                split::with_groups(&asked).map(Pick::Only)
            }
            (None, None) if remote => Ok(Pick::Shards(1)),
            (None, None) => Ok(Pick::Shards((cores / CORES_EACH).clamp(1, MOST))),
            (Some(n), None) => match n.parse() {
                Ok(n) if n > 1 && remote => Err(format!(
                    "--shards {n} needs the in-process server, not --url"
                )),
                Ok(n) if (1..=MOST).contains(&n) => Ok(Pick::Shards(n)),
                _ => Err(format!(
                    "--shards needs a number of shards from 1 to {MOST}"
                )),
            },
        }
    }

    /// The registered steps this process does not run.
    pub fn left_out(&self) -> Vec<&'static str> {
        match self {
            Pick::Shards(_) => vec![],
            Pick::Only(own) => {
                let mut all = crate::steps::names();
                all.retain(|s| !own.contains(s));
                all
            }
        }
    }
}

/// Take `name` and its value out of `args`.
fn value_of(args: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    let Some(at) = args.iter().position(|a| a == name) else {
        return Ok(None);
    };
    if at + 1 >= args.len() {
        return Err(format!("{name} needs a value"));
    }
    let value = args.remove(at + 1);
    args.remove(at);
    Ok(Some(value))
}

/// A shard that runs: the steps it was given, the file it writes and its process.
struct Running {
    own: Vec<&'static str>,
    file: PathBuf,
    files_dir: Option<PathBuf>,
    child: Result<Child, String>,
}

/// Start shard `k`. Its standard input stays open as long as this process lives: a shard ends when it closes ([`orphaned`]).
async fn start(k: u32, own: Vec<&'static str>) -> Running {
    let file = std::env::temp_dir().join(format!("headla-shard-{}-{k}.json", std::process::id()));
    let run = headla::Config::from_env();
    let place = run
        .as_ref()
        .map_err(String::clone)
        .and_then(|run| Place::of(k, &run.database_url, &run.redis_url));
    let files_dir = place.as_ref().ok().and_then(|p| p.files_dir.clone());
    let child = async {
        let place = place?;
        place.prepare(k, run?.database_ca_file.as_deref()).await?;
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        Command::new(program)
            .envs(place.files_dir.map(|dir| (crate::env::FILES_DIR, dir)))
            .args(["--only", &own.join(","), "--full-self-test"])
            .arg(&file)
            // The run may have its addresses from files; the shard has its own.
            .env_remove("DATABASE_URL_FILE")
            .env_remove("REDIS_URL_FILE")
            .env("DATABASE_URL", place.database_url)
            .env("REDIS_URL", place.redis_url)
            .env(crate::env::SHARD, k.to_string())
            .stdin(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("could not start: {e}"))
    }
    .await;
    Running {
        own,
        file,
        files_dir,
        child,
    }
}

/// Wait for a shard to end and read what it wrote; with it, what went wrong with the shard itself.
async fn finished(shard: &mut Running) -> (Option<Value>, Option<String>) {
    let child = match &mut shard.child {
        Ok(child) => child,
        Err(why) => return (None, Some(why.clone())),
    };
    // `wait` would close the input first, and with it end the shard.
    let input = child.stdin.take();
    let ended = child.wait().await;
    drop(input);
    let read = std::fs::read_to_string(&shard.file).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&shard.file);
    if let Some(dir) = &shard.files_dir {
        let _ = std::fs::remove_dir_all(dir);
    }
    let read = read.and_then(|text| serde_json::from_str(&text).map_err(|e| e.to_string()));
    // Exit code 1 says that a step failed, and so does the report.
    let by_itself = matches!(&ended, Ok(status) if matches!(status.code(), Some(0 | 1)));
    let how = ended.map_or_else(|e| e.to_string(), |status| status.to_string());
    match read {
        Ok(written) if by_itself => (Some(written), None),
        Ok(written) => (Some(written), Some(format!("ended with {how}"))),
        Err(e) => {
            let why = format!("ended with {how}; its report could not be read: {e}");
            (None, Some(why))
        }
    }
}

/// Run the full self-test in `shards` shards and write the joined report to `path`; the exit code.
pub async fn run(shards: usize, path: &Path) -> i32 {
    let mut report = Report::default();
    let mut running = vec![];
    for (k, own) in (0..).zip(split::split(shards, &crate::steps::names())) {
        running.push(start(k, own).await);
    }
    let ended = futures::future::join_all(running.iter_mut().map(finished)).await;
    for (k, (shard, (written, wrong))) in running.iter().zip(ended).enumerate() {
        if let Some(why) = wrong {
            eprintln!("shard {k}: {why}");
            report.notes.push(format!("shard {k}: {why}"));
        }
        join::join(&mut report, k, &shard.own, written.as_ref());
    }
    i32::from(!report.write(path))
}

/// Ends when this process is a shard and the run that started it is gone, so a run that is killed leaves no shard behind; never ends in a
/// process that is not a shard. A thread of its own reads: a read on the runtime's threads would hold up the end of the program.
pub async fn orphaned() {
    if crate::env::get(crate::env::SHARD).is_err() {
        return std::future::pending().await;
    }
    let (gone, wait) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        let _ = gone.send(());
    });
    let _ = wait.await;
}

#[cfg(test)]
#[path = "pick_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "finished_tests.rs"]
mod finished_tests;
