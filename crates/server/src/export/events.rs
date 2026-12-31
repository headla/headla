//! The security events, from the log to the export queue: a `tracing` layer next to the one that writes standard
//! error copies each event of the target `headla::security` into the [`EventQueue`] (kept in
//! `headla_services::activity::export::events`), and the exporter sends them to the sink beside the
//! activity entries. The queue of this process is made on the first call of [`queue`].

pub use headla_services::activity::export::events::*;

use std::sync::{Arc, OnceLock};
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

/// The queue of this process, once the log was set up with the export on.
static QUEUE: OnceLock<Arc<EventQueue>> = OnceLock::new();

/// The queue the export layer fills; made on the first call.
pub fn queue() -> Arc<EventQueue> {
    QUEUE.get_or_init(Arc::default).clone()
}

/// Copies the events of `headla::security` into the queue.
#[derive(Debug)]
pub struct ExportLayer {
    queue: Arc<EventQueue>,
}

impl ExportLayer {
    pub fn new(queue: Arc<EventQueue>) -> ExportLayer {
        ExportLayer { queue }
    }
}

/// Reads the `event` and `message` fields of an event.
#[derive(Default)]
struct Fields {
    event: String,
    message: String,
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "event" {
            self.event = value.to_string();
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.message = format!("{value:?}");
        }
    }
}

impl<S: Subscriber> Layer<S> for ExportLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        self.queue.push(
            &crate::export::time::now_rfc3339(),
            &fields.event,
            &fields.message,
        );
    }
}
