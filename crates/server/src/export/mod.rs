//! The log export in the binary: the work is in `headla_services::activity::export` (the exporter, the sinks,
//! the settings), over the repository trait of `headla-db`; the signing is in `headla-net`. Here are what only
//! the binary can do: the `tracing` layer that copies the security events into the export queue (`events`),
//! the time of an event (`time`), and `start`, which gives the exporter the PostgreSQL repository.

pub mod events;
pub mod time;

pub use headla_services::activity::export::{Settings, EVERY};

use std::sync::Arc;

/// Start the exporter when a sink is on. The offsets are in the database, so a restart goes on
/// where this one stopped.
pub fn start(
    db: &headla_db::Db,
    settings: &Settings,
) -> Option<Arc<headla_services::activity::export::run::Exporter>> {
    headla_services::activity::export::start(
        headla_db::PgExport { db: db.clone() },
        settings,
        events::queue(),
    )
}
