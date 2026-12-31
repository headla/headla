//! Start the server under test, run a check mode, clean up.

use crate::report::Report;
use crate::shards::{self, Pick};
use crate::target::Target;
use crate::{screenshot, steps};
use headla::{connections, start, Config, Started};
use std::path::{Path, PathBuf};

pub enum Mode {
    Screenshot(PathBuf),
    /// Pictures of every page into a folder.
    Batch(PathBuf),
    /// Pictures of the components gallery into a folder.
    Gallery(PathBuf),
    /// The full self-test: every step, in shards when the machine has the cores (issue #1062).
    SelfTest(PathBuf),
    /// The core loop only: move, act and hud, in a few seconds.
    CoreLoop(PathBuf),
    /// Measure every screen on a phone and a tablet and print the problems.
    Phone,
    /// The benchmark suite (issue #126): starts a server process of its own; the JSON file is the report.
    Bench(PathBuf),
    /// Compare two folders of pictures (needs no server).
    Compare(PathBuf, PathBuf),
}

/// Write a failed report when the server could not start: every step of the run failed for that reason.
fn write_start_failure(mode: &Mode, pick: &Pick, e: &str) {
    if let Mode::SelfTest(path) | Mode::CoreLoop(path) = mode {
        let mut r = Report::without(pick.left_out());
        for step in steps::names()
            .into_iter()
            .filter(|s| pick.left_out().iter().all(|l| l != s))
        {
            r.record(step, false, e);
        }
        r.write(path);
    }
}

/// Start Headla in-process with `cfg` (a throw-away schema) and serve it on a free port.
pub async fn serve_local(cfg: Config) -> Result<(Started, String), String> {
    let cfg = crate::fake_store::s3_when_asked(cfg).await?;
    // Several browsers sign in as the same person at once; the usual per-person limit (600
    // reads a minute) is for one person, so this server allows ten times as many.
    let cfg = Config {
        rate_limit: if cfg.rate_limit.is_empty() {
            "6000".into()
        } else {
            cfg.rate_limit
        },
        rate_limit_writes: if cfg.rate_limit_writes.is_empty() {
            "1200".into()
        } else {
            cfg.rate_limit_writes
        },
        ..cfg
    };
    // The port is taken first: the public address of the check server is the one it listens on (issue #263), so the redirect
    // addresses the admin shows are the addresses the browser uses.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("could not open a port for the check server: {e}"))?;
    let address = listener
        .local_addr()
        .map_err(|e| format!("could not read the port of the check server: {e}"))?;
    let cfg = cfg.listening_at("127.0.0.1", address.port());
    let started = start(&cfg).await.map_err(|e| e.to_string())?;
    if !started.services.ctx.cache.is_up().await {
        eprintln!("Redis is not reachable; reading straight from PostgreSQL.");
    }
    let base = format!("http://{address}");
    tokio::spawn(connections::serve(
        listener,
        started.services.clone(),
        started.edge.clone(),
    ));
    Ok((started, base))
}

/// The server a check mode runs against: demo content and logins, unless
/// `HEADLA_CHECK_EMPTY=1` asks for an empty project (to see the setup page).
pub(crate) async fn local() -> Result<(Target, String), String> {
    let restore = crate::env::get("HEADLA_CHECK_RESTORE")
        .ok()
        .filter(|p| !p.is_empty());
    let demo = restore.is_none() && crate::env::get("HEADLA_CHECK_EMPTY").as_deref() != Ok("1");
    let cfg = Config {
        demo_password: Some(crate::password::demo().to_string()),
        ..Config::for_check(std::process::id(), "main", demo)?
    };
    // The project of the last release, loaded before the server starts: its start runs this build's migrations on it.
    if let Some(path) = restore {
        crate::restore::load(&cfg, &path).await?;
    }
    let (started, base) = serve_local(cfg).await?;
    Ok((Target::Local(Box::new(started)), base))
}

/// For a step's own test (issue #530): run `check` on a fresh in-process demo server, assert that the step `name` passed, and
/// hand back the server and the administrator's token, for the test's own look at what the step left behind.
#[cfg(test)]
pub(crate) async fn passes_on_a_fresh_server(
    name: &str,
    check: impl AsyncFnOnce(&Target, &mut crate::report::Report),
) -> (Target, Option<String>) {
    let (target, _) = local().await.unwrap();
    let mut report = crate::report::Report::default();
    check(&target, &mut report).await;
    let step = report.steps.iter().find(|s| s.name == name).unwrap();
    assert!(step.passed, "{}", step.detail);
    let admin = target
        .login("admin@example.com", crate::password::demo())
        .await;
    (target, admin)
}

/// Every picture of `--screenshots`: the pages of the admin, then (the server is in this process) the screens of the providers.
async fn pictures(target: &Target, base: &str, dir: &Path) -> Result<usize, String> {
    // `HEADLA_SCREENSHOT_ONLY=providers`: only the screens of the providers (the others are unchanged).
    let which = crate::env::get("HEADLA_SCREENSHOT_ONLY");
    // `HEADLA_SCREENSHOT_ONLY=webhooks`: only the screens of the webhooks (issue #242), light, desktop and phone.
    if which.as_deref() == Ok("webhooks") {
        return match target.local() {
            Some(_) => crate::batch_webhooks::take(target, base, dir).await,
            None => Err("the pictures of the webhooks need the in-process server".into()),
        };
    }
    let only = which.as_deref() == Ok("providers");
    let mut taken = if only {
        0
    } else {
        crate::batch::take_all(base, dir).await?
    };
    if target.local().is_some() {
        taken += crate::batch_providers::take(target, base, dir).await?;
    }
    Ok(taken)
}

/// A picture. With `HEADLA_SCREENSHOT_JOBS=1` the sample jobs run first, so the
/// Jobs page has something to show (a finished, a failed and a queued job).
async fn shoot(target: &Target, base: &str, path: &Path) -> i32 {
    let want_jobs = crate::env::get("HEADLA_SCREENSHOT_JOBS").as_deref() == Ok("1");
    let rig = match target.local() {
        Some(local) if want_jobs => steps::jobs::queue::start(local).await.ok(),
        _ => None,
    };
    if rig.is_some() {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
    let code = screenshot::take(base, path).await;
    if let Some(rig) = rig {
        rig.stop().await;
    }
    code
}

/// The core loop, as a person would use the admin: the three steps `move`, `act` and `hud`, and
/// nothing else, so it ends in seconds. The other steps are not expected in this report.
async fn core_loop(target: &Target, base: &str, path: &Path) -> i32 {
    let mut r = Report::default();
    r.skipped = steps::names()
        .into_iter()
        .filter(|s| !["move", "act", "hud"].contains(s))
        .collect();
    crate::plan::core_loop(target, base, &mut r).await;
    if r.write(path) {
        0
    } else {
        1
    }
}

async fn self_test(target: &Target, base: &str, path: &Path, pick: &Pick) -> i32 {
    let mut r = Report::without(pick.left_out());
    if target.local().is_none() {
        r.skipped.extend(steps::local_only());
        r.notes.push(format!(
            "ran against {base}; storage, cache and access need the in-process server"
        ));
    }
    // The queue runs on two instances for the whole run: the Jobs page needs it.
    let rig = match target.local() {
        Some(local) => steps::jobs::queue::start(local)
            .await
            .ok()
            .map(|rig| (local, rig)),
        None => None,
    };
    if let Some((local, rig)) = rig.as_ref().filter(|_| r.wants("queue")) {
        rig.check(local, target, &mut r).await;
    }
    crate::plan::run(target, base, &mut r).await;
    steps::run_autos(None, target, base, &mut r).await;
    without_a_browser(target, &mut r).await;
    if let Some((_, rig)) = rig {
        rig.stop().await;
    }
    if r.write(path) {
        0
    } else {
        1
    }
}

/// The steps that call the API, or open browsers of their own, after the main browser has closed.
async fn without_a_browser(target: &Target, r: &mut Report) {
    crate::plan::wanted! { r:
        "api" => steps::system::api::check(target, r).await,
        "problems" => steps::system::problems::check(target, r).await,
        "settings" => steps::settings::api::check(target, r).await,
    }
    if let Some(local) = target.local() {
        crate::plan::wanted! { r:
            "storage" => steps::system::storage::check(local, r).await,
            "access" => steps::access::check(target, local, r).await,
            "cache" => steps::system::cache::check(target, local, r).await,
            "setup" => steps::auth::setup::check(r).await,
            "phone-setup" => steps::ui::phone::setup_page(r).await,
        }
    }
}

/// Run `mode` against `url`, or against a fresh in-process server when None.
pub async fn run(mode: Mode, url: Option<String>, pick: Pick) -> i32 {
    if let Mode::Compare(a, b) = &mode {
        return crate::compare::run(a, b);
    }
    // Every other mode uses the database or the demo password: a setting that cannot be read ends the run and says why.
    let config = match Config::from_env() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("{e}");
            write_start_failure(&mode, &pick, &e);
            return 1;
        }
    };
    // The benchmark measures a server process of its own, so it needs neither the in-process server nor a URL.
    if let Mode::Bench(out) = &mode {
        return crate::bench::run(Some(out.clone()), &config.database_url).await;
    }
    if let (Mode::SelfTest(path), Pick::Shards(n)) = (&mode, &pick) {
        if *n > 1 {
            return shards::run(*n, path).await;
        }
    }
    let (target, base) = match url {
        Some(u) => (Target::Remote(u.trim_end_matches('/').to_string()), u),
        None => match local().await {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{e}");
                write_start_failure(&mode, &pick, &e);
                return 1;
            }
        },
    };
    let code = tokio::select! {
        code = run_on(&target, &base, &mode, &pick) => code,
        () = shards::orphaned() => 1,
    };
    if let Some(local) = target.local() {
        local.discard().await;
    }
    code
}

/// Run `mode` on the server that was started, or that was there.
async fn run_on(target: &Target, base: &str, mode: &Mode, pick: &Pick) -> i32 {
    match mode {
        Mode::Screenshot(path) => shoot(target, base, path).await,
        Mode::SelfTest(path) => self_test(target, base, path, pick).await,
        Mode::CoreLoop(path) => core_loop(target, base, path).await,
        Mode::Compare(..) | Mode::Bench(..) => 0,
        Mode::Phone => crate::steps::ui::phone::print(base).await,
        Mode::Gallery(dir) => match crate::batch::take_gallery(base, dir).await {
            Ok(n) => {
                println!("{n} pictures in {}", dir.display());
                0
            }
            Err(e) => {
                eprintln!("gallery pictures failed: {e}");
                1
            }
        },
        Mode::Batch(dir) => match pictures(target, base, dir).await {
            Ok(n) => {
                println!("{n} pictures in {}", dir.display());
                0
            }
            Err(e) => {
                eprintln!("screenshots failed: {e}");
                1
            }
        },
    }
}
