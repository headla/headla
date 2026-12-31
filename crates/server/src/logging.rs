//! The server log: where it goes and in which format (ASVS 5.0.0 V16.2.3: logs go only to the places
//! the inventory names; V16.2.4: a format a log processor can read). Everything is written to
//! standard error. `HEADLA_LOG_FORMAT=json` makes each event one JSON object with a UTC timestamp
//! (`timestamp`, RFC 3339), `level`, `target` and `fields`, which a log processor can parse; the default is
//! the readable text form. `RUST_LOG` picks what is written (default `warn`, and `info` for the
//! security events of the target `headla::security`). See `docs/security/logging.md`.

use crate::export::events::{queue, EventQueue, ExportLayer};
use std::sync::Arc;
use tracing::{Level, Subscriber};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::{EnvFilter, Layer, Registry};

/// The filter when `RUST_LOG` is not set.
pub const DEFAULT_FILTER: &str = "warn,headla::security=info";

/// The format of the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Text,
    Json,
}

/// `HEADLA_LOG_FORMAT`: `json` (any case) or anything else for the text form.
pub fn format_from(value: Option<&str>) -> LogFormat {
    match value.map(|v| v.trim().to_lowercase()).as_deref() {
        Some("json") => LogFormat::Json,
        _ => LogFormat::Text,
    }
}

/// `RUST_LOG`: which events are written; [`DEFAULT_FILTER`] when it is not set or cannot be read.
pub fn filter_from(value: Option<&str>) -> EnvFilter {
    value
        .and_then(|v| EnvFilter::try_new(v).ok())
        .unwrap_or_else(|| EnvFilter::new(DEFAULT_FILTER))
}

/// A subscriber that writes to `writer` in `format`, filtered by `filter`.
pub fn subscriber<W>(
    format: LogFormat,
    filter: EnvFilter,
    writer: W,
) -> Box<dyn Subscriber + Send + Sync>
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    subscriber_with(format, filter, writer, None)
}

/// The same, and with the log export on (`events` is the queue the security events go to for the
/// sink, whatever `filter` says about the standard-error log: `RUST_LOG=error` does not stop the
/// export of a `headla::security` event).
pub fn subscriber_with<W>(
    format: LogFormat,
    filter: EnvFilter,
    writer: W,
    events: Option<Arc<EventQueue>>,
) -> Box<dyn Subscriber + Send + Sync>
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let export = events.map(|q| {
        ExportLayer::new(q).with_filter(Targets::new().with_target("headla::security", Level::INFO))
    });
    let fmt = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .with_ansi(false);
    match format {
        LogFormat::Json => Box::new(
            Registry::default()
                .with(export)
                .with(fmt.json().with_filter(filter)),
        ),
        LogFormat::Text => Box::new(
            Registry::default()
                .with(export)
                .with(fmt.with_filter(filter)),
        ),
    }
}

/// Start logging to standard error as the environment says. `exported`: a sink of the log export is on.
pub fn init(exported: bool) {
    let filter = filter_from(crate::config::log_filter().as_deref());
    let format = format_from(crate::config::log_format().as_deref());
    // The security events also go to the log export when an operator named a sink.
    let events = exported.then(queue);
    let _ = tracing::subscriber::set_global_default(subscriber_with(
        format,
        filter,
        std::io::stderr,
        events,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_asked_for_by_name_and_everything_else_is_text() {
        assert_eq!(format_from(Some("json")), LogFormat::Json);
        assert_eq!(format_from(Some(" JSON ")), LogFormat::Json);
        assert_eq!(format_from(Some("text")), LogFormat::Text);
        assert_eq!(format_from(Some("")), LogFormat::Text);
        assert_eq!(format_from(None), LogFormat::Text);
    }

    // Closest test: `json_is_asked_for_by_name_and_everything_else_is_text`. It cannot be extended because it reads the format, not the
    // filter.
    #[test]
    fn the_filter_is_the_one_given_or_the_default_when_there_is_none_or_it_cannot_be_read() {
        assert_eq!(filter_from(Some("error")).to_string(), "error");
        let default = EnvFilter::new(DEFAULT_FILTER).to_string();
        assert_eq!(filter_from(None).to_string(), default);
        assert_eq!(filter_from(Some("headla=loud")).to_string(), default);
    }
}
