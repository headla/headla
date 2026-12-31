//! `headla`: the production binary. Serves the REST API and the web admin;
//! `db reset` for development; check modes run the separate `headla-check`.
#![warn(clippy::print_stdout, clippy::print_stderr)] // `headla::output` says why

mod cli;
mod db_reset;
mod serve;
mod worker;

use cli::Command;
use headla::output::{say, warn};
use headla::Config;
use std::future::Future;

/// Run `headla-check` (next to this binary) with the same arguments.
fn run_check(args: &[String]) -> i32 {
    let name = if cfg!(windows) {
        "headla-check.exe"
    } else {
        "headla-check"
    };
    let next_to_me = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)))
        .filter(|p| p.exists());
    let Some(path) = next_to_me else {
        warn("The self-test lives in headla-check. Build it with `cargo build -p headla-check`.");
        return 2;
    };
    match std::process::Command::new(path).args(args).status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            warn(format_args!("could not run headla-check: {e}"));
            1
        }
    }
}

fn runtime() -> Option<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .map_err(|e| warn(format_args!("could not start the async runtime: {e}")))
        .ok()
}

/// How long the end of the process waits for work on blocking threads, which cannot be cut (a slow name lookup, a read that
/// hangs). Together with the stop itself it has to fit in the 10 seconds that `docker stop` gives (issue #1690).
const LEFTOVERS: std::time::Duration = std::time::Duration::from_secs(2);

/// Run `work` to its end on a runtime of its own and give its exit code.
fn run_to_end(work: impl std::future::Future<Output = i32>) -> i32 {
    let Some(rt) = runtime() else {
        return 1;
    };
    let code = rt.block_on(work);
    rt.shutdown_timeout(LEFTOVERS);
    code
}

/// Run a command that needs the configuration; one that cannot be read stops it before anything is touched.
fn with_config<F: Future<Output = i32>>(
    cfg: Result<Config, String>,
    command: impl FnOnce(Config) -> F,
) -> i32 {
    match cfg {
        Ok(cfg) => run_to_end(command(cfg)),
        Err(why) => {
            warn(why);
            1
        }
    }
}

fn main() {
    let cfg = Config::from_env();
    headla::logging::init(cfg.as_ref().is_ok_and(|c| c.log_export.enabled()));
    // Behind the guards of requests and jobs: every other panic is logged with its message.
    headla::panics::install();
    // One TLS crypto provider for the whole process: aws-lc-rs, post-quantum key exchange first (issue #951).
    headla::tls::install_provider();
    let code = match cli::parse(std::env::args().skip(1).collect()) {
        Command::Help => {
            say(cli::USAGE.trim_end());
            0
        }
        Command::Unknown(a) => {
            warn(format_args!("Unknown option {a}\n\n{}", cli::USAGE));
            2
        }
        Command::Check(args) => run_check(&args),
        Command::DbReset { demo } => with_config(cfg, |cfg| db_reset::run(cfg, demo)),
        Command::Serve {
            host,
            port,
            demo,
            demo_public,
            workers,
        } => with_config(cfg, |cfg| {
            serve::run(cfg, (&host, port), (demo, demo_public), workers)
        }),
        Command::SecretRotate => {
            with_config(cfg, |cfg| async move { headla::rotate::rotate(&cfg).await })
        }
        Command::TakeOver => {
            with_config(
                cfg,
                |cfg| async move { headla::project::take_over(&cfg).await },
            )
        }
        Command::NewProjectId => {
            with_config(
                cfg,
                |cfg| async move { headla::project::renew_id(&cfg).await },
            )
        }
        Command::Worker => with_config(cfg, worker::run),
    };
    std::process::exit(code);
}
