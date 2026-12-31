//! `headla db reset` (development only): drop and recreate the database, then
//! create the tables again, with demo content when asked (`--demo`). Refuses
//! unless HEADLA_DEV=1, and when `plan` refuses the settings (as it does a connection to another machine
//! that may be plain, issue #1821). The project keeps its id, so the files in its folder or bucket stay its own.

use headla::output::{say, warn};
use headla::{demo, start_showing, stop::Whole, Config};
use headla_db::reset_project;

pub async fn run(cfg: Config, demo: bool) -> i32 {
    if !headla::config::dev_mode() {
        warn("`headla db reset` deletes every table and row. It only runs with HEADLA_DEV=1.");
        return 2;
    }
    let cfg = Config {
        demo: demo || cfg.demo,
        ..cfg
    };
    let project = match headla::database(&cfg) {
        Ok(p) => p,
        Err(e) => {
            warn(e);
            return 1;
        }
    };
    let name = match reset_project(&project).await {
        Ok(n) => n,
        Err(e) => {
            warn(e);
            return 1;
        }
    };
    // The logins are shown as soon as they exist: the content that follows can fail.
    match start_showing(&cfg, &Whole::default(), demo::print_logins).await {
        Ok(s) => {
            s.services.ctx.cache.clear_prefix().await;
            s.db.pool.close().await;
            let content = if cfg.demo {
                "with fresh demo content and the demo logins above"
            } else {
                "empty: open /admin to finish the first-run setup"
            };
            say(format_args!(
                "Database \"{name}\" was dropped and created again, {content}."
            ));
            0
        }
        Err(e) => {
            warn(format_args!(
                "Database \"{name}\" was recreated, but setting it up failed: {e}"
            ));
            1
        }
    }
}
