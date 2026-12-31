//! The log export (OWASP ASVS 5.0.0 V16.4.3: logs are securely transmitted to a logically separate
//! system, so that if the application is breached the logs are not compromised; OWASP Logging
//! Cheat Sheet, "Attacks on Logs", "Integrity" and "Deployment and operation": protect logs by
//! sending them to a place the application cannot write to). Off unless the operator names a sink. A sink is a module
//! in `sinks/`: it names the variables it reads, builds itself from their values and checks them (`SinkKind`), so a new sink is one
//! file and edits nothing else; `docs/reference/log-export.md` is written from the sinks. The built-in ones are an append-only file
//! of JSON lines and a webhook that gets each batch as a `POST` signed with HMAC-SHA256.
//!
//! What is sent: every entry of the activity list, in order, with an offset per sink in the
//! database (nothing twice, nothing lost: [`run`]), and the security events of the server log
//! (`headla::security`: copied into a queue ([`events`]), stored in the database and sent from there
//! with an offset per sink, so a killed process sends them after its restart). While a sink is on, the
//! retention of the activity list keeps an entry until every sink has it, and the stored security
//! events are removed once every sink has them. See `docs/security/logging.md`.

pub mod events;
pub mod run;
pub mod settings;
pub mod sinks;

pub use settings::{reference_page, secret, Settings, Values};

use async_trait::async_trait;
use headla_core::presentation::OptionSpec;
use headla_core::transport::Allowed;
use headla_core::Entry;
use headla_db::ExportRepository;
use run::Exporter;
use std::sync::Arc;
use std::time::Duration;

/// One entry on its way: its JSON object as one line, and the id of an activity entry (events have
/// none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub line: String,
    pub id: Option<i64>,
}

/// A place the log export can send to. A sink takes a batch of entries, each one JSON object, and either
/// keeps all of them or says it did not; the exporter moves its offset only after "kept all".
#[async_trait]
pub trait Sink: Send + Sync {
    /// `file` or `webhook`: the name of the sink's offset.
    fn name(&self) -> &'static str;
    /// The id of the last activity entry the sink already holds, when it can tell (a file after a
    /// crash between the write and the offset), else 0.
    async fn floor(&self) -> i64 {
        0
    }
    /// The same for the security events: the sequence number of the last one the sink already holds,
    /// when it can tell (a file after a crash), else 0.
    async fn security_floor(&self) -> i64 {
        0
    }
    /// Keep all of `items`, in order, or say why not.
    async fn deliver(&self, items: &[Item]) -> Result<(), String>;
}

/// A kind of sink: one module in `sinks/` with `pub static ENTRY`, its id the name of its offset. It says what it is, names the
/// variables it reads (the key of each option is the name of a variable; [`secret`] declares one that holds a secret), builds its sink from their values, or says it is not
/// asked for (None), and checks them.
pub trait SinkKind: Entry {
    /// One sentence on what the sink does with the entries (written into the reference page).
    fn about(&self) -> &'static str;

    /// The variables the sink reads: the key of an option is the name of the variable.
    fn options(&self) -> &'static [OptionSpec];

    /// The sink, when its variables ask for one.
    fn build(&self, values: &Values) -> Option<Arc<dyn Sink>>;

    /// What is wrong with the values, or a warning about what was accepted that is weaker than it should be. A sink that is not asked
    /// for has nothing wrong.
    fn check(&self, values: &Values, allowed: &Allowed) -> Result<Option<String>, String>;
}

/// How often the exporter looks for something new.
pub const EVERY: Duration = Duration::from_secs(2);

/// Start the exporter when a sink is on. The offsets are in the database, so a restart goes on
/// where this one stopped.
pub fn start(
    export: impl ExportRepository + 'static,
    settings: &Settings,
    events: Arc<events::EventQueue>,
) -> Option<Arc<Exporter>> {
    if !settings.enabled() {
        return None;
    }
    let exporter = Arc::new(Exporter::new(export, settings.sinks(), Some(events)));
    exporter.clone().spawn(EVERY);
    Some(exporter)
}
