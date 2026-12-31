//! `headla worker`: run only the background job workers (no web server), until
//! Ctrl+C or SIGTERM. Running jobs finish first. Start as many as the load needs; they share
//! the queue, and a repeating job still runs once per tick.

use headla::output::{say, warn};
use headla::{jobs, start, Config};

pub async fn run(mut cfg: Config) -> i32 {
    // A worker never adds demo content.
    cfg.demo = false;
    let mut asked = Box::pin(headla::stop::asked());
    let whole = headla::stop::Whole::default();
    let started = match headla::stop::unless_asked(&mut asked, start(&cfg), &whole).await {
        Ok(None) => {
            headla::security::stopping("worker");
            return 0;
        }
        Ok(Some(s)) => s,
        Err(e) => {
            warn(e);
            return 1;
        }
    };
    let workers = jobs::run(&started);
    let exporter = headla::export::start(&started.db, &started.log_export);
    headla::security::started("worker", false, true);
    say(format_args!(
        "Headla worker is running (queue {}).",
        jobs::queue(&started).name()
    ));
    say("Press Ctrl+C to stop; running jobs finish first.");
    asked.await;
    headla::security::stopping("worker");
    headla::stop::in_background(Some(workers), exporter).await;
    0
}
