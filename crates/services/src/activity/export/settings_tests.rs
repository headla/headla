//! The settings of the log export: collected from the variables every sink names, held by sink id, checked by the sink, never
//! printed. A third sink (written here, outside the folder of the sinks, and added with `Registry::with`) gets its variables read,
//! checked and described without an edit to the settings.

use super::super::{Item, Sink, SinkKind};
use super::sinks::builtin;
use super::*;
use async_trait::async_trait;
use headla_core::presentation::{option, OptionKind, OptionSpec};
use headla_core::{Entry, Registry};

/// The environment of a test: these variables and no others.
fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| {
        vars.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.to_string())
    }
}

fn settings(vars: &[(&str, &str)]) -> Settings {
    Settings::collect(env(vars), env(vars))
}

#[test]
fn a_blank_value_is_not_set_and_nothing_is_read_that_no_sink_names() {
    assert!(!settings(&[
        ("HEADLA_LOG_EXPORT_FILE", " "),
        ("HEADLA_LOG_EXPORT_URL", "")
    ])
    .enabled());
    let s = settings(&[
        ("HEADLA_LOG_EXPORT_FILE", " /var/log/headla-export.jsonl "),
        ("HEADLA_UNRELATED", "x"),
    ]);
    assert_eq!(
        s.values("file").get("HEADLA_LOG_EXPORT_FILE"),
        Some("/var/log/headla-export.jsonl"),
        "trimmed"
    );
    assert_eq!(s.values("file").get("HEADLA_UNRELATED"), None);
    assert!(s.values("webhook").is_empty() && s.values("no-such-sink").is_empty());
}

#[test]
fn the_values_of_each_sink_are_those_of_the_variables_it_names() {
    let s = settings(&[
        ("HEADLA_LOG_EXPORT_FILE", "/tmp/x"),
        ("HEADLA_LOG_EXPORT_URL", "https://x/in"),
        (
            "HEADLA_LOG_EXPORT_SECRET",
            "a-secret-of-some-length-0123456789",
        ),
    ]);
    assert_eq!(s.names(), ["file", "webhook"]);
    assert_eq!(s.sinks().len(), 2);
    assert_eq!(
        s.values("webhook").get("HEADLA_LOG_EXPORT_SECRET"),
        Some("a-secret-of-some-length-0123456789")
    );
    assert_eq!(
        s.values("file").get("HEADLA_LOG_EXPORT_SECRET"),
        None,
        "a sink holds only its own"
    );
    // A secret with no URL is not a sink.
    let alone = settings(&[(
        "HEADLA_LOG_EXPORT_SECRET",
        "a-secret-of-some-length-0123456789",
    )]);
    assert!(!alone.enabled() && alone.names().is_empty() && alone.sinks().is_empty());
    // Issue #1502: what holds a secret is asked of the reader of secrets, the rest of the plain one.
    let from = |reader: &'static str| move |_: &str| Some(reader.to_string());
    let s = Settings::collect(from("plain"), from("secret"));
    let webhook = s.values("webhook");
    assert_eq!(webhook.get("HEADLA_LOG_EXPORT_SECRET"), Some("secret"));
    assert_eq!(webhook.get("HEADLA_LOG_EXPORT_URL"), Some("secret"));
    let file = s.values("file").get("HEADLA_LOG_EXPORT_FILE");
    assert_eq!(file, Some("plain"));
}

#[test]
fn no_value_is_ever_printed() {
    let s = settings(&[
        ("HEADLA_LOG_EXPORT_FILE", "/var/log/private-place.jsonl"),
        (
            "HEADLA_LOG_EXPORT_URL",
            "https://logs.example.com/secret-path",
        ),
        (
            "HEADLA_LOG_EXPORT_SECRET",
            "a-secret-of-some-length-0123456789",
        ),
    ]);
    let shown = format!("{s:?} {:?}", s.values("webhook"));
    for hidden in [
        "a-secret-of-some",
        "private-place",
        "secret-path",
        "logs.example.com",
    ] {
        assert!(!shown.contains(hidden), "{shown}");
    }
    assert!(
        shown.contains("HEADLA_LOG_EXPORT_SECRET"),
        "the names of the variables that are set are shown: {shown}"
    );
}

#[test]
fn a_webhook_needs_a_long_secret_and_tls_to_another_machine_unless_named() {
    let none = Allowed::default();
    let secret = "0123456789abcdef0123456789abcdef";
    let ok = |url: &str, secret: Option<&str>| {
        let mut vars = vec![("HEADLA_LOG_EXPORT_URL", url)];
        if let Some(s) = secret {
            vars.push(("HEADLA_LOG_EXPORT_SECRET", s));
        }
        settings(&vars).check(&none)
    };
    assert_eq!(ok("https://logs.example.com/in", Some(secret)), Ok(None));
    assert!(ok("https://logs.example.com/in", None)
        .unwrap_err()
        .contains("HEADLA_LOG_EXPORT_SECRET"));
    assert!(ok("https://logs.example.com/in", Some("short")).is_err());
    assert!(ok("ftp://logs.example.com", Some(secret)).is_err());
    assert!(ok("http://logs.example.com/in", Some(secret))
        .unwrap_err()
        .contains("`export`"));
    assert_eq!(ok("http://127.0.0.1:9000/in", Some(secret)), Ok(None));
    let named = settings(&[
        ("HEADLA_LOG_EXPORT_URL", "http://logs.example.com/in"),
        ("HEADLA_LOG_EXPORT_SECRET", secret),
    ])
    .check(&Allowed::parse("export"));
    assert!(matches!(named, Ok(Some(_))));
    assert_eq!(
        settings(&[("HEADLA_LOG_EXPORT_FILE", "/tmp/x")]).check(&none),
        Ok(None),
        "a file needs nothing"
    );
    assert_eq!(
        settings(&[]).check(&none),
        Ok(None),
        "no sink, nothing to check"
    );
}

/// A third sink, as one module would write it: its own variables, its own check.
#[derive(Debug)]
struct Syslog;

static SYSLOG: Syslog = Syslog;

const SYSLOG_OPTIONS: &[OptionSpec] = &[
    option(
        "HEADLA_LOG_EXPORT_SYSLOG",
        "Syslog address",
        OptionKind::Text,
    ),
    option(
        "HEADLA_LOG_EXPORT_SYSLOG_FACILITY",
        "Facility",
        OptionKind::Text,
    ),
];

impl Entry for Syslog {
    fn id(&self) -> &'static str {
        "syslog"
    }
    fn order(&self) -> u16 {
        30
    }
}

struct SyslogSink;

#[async_trait]
impl Sink for SyslogSink {
    fn name(&self) -> &'static str {
        "syslog"
    }
    async fn deliver(&self, _items: &[Item]) -> Result<(), String> {
        Ok(())
    }
}

impl SinkKind for Syslog {
    fn about(&self) -> &'static str {
        "Each entry as a syslog message."
    }
    fn options(&self) -> &'static [OptionSpec] {
        SYSLOG_OPTIONS
    }
    fn build(&self, values: &Values) -> Option<Arc<dyn Sink>> {
        values
            .get("HEADLA_LOG_EXPORT_SYSLOG")
            .map(|_| Arc::new(SyslogSink) as Arc<dyn Sink>)
    }
    fn check(&self, values: &Values, _allowed: &Allowed) -> Result<Option<String>, String> {
        match values.get("HEADLA_LOG_EXPORT_SYSLOG") {
            Some(a) if !a.starts_with("udp://") && !a.starts_with("tcp://") => {
                Err("HEADLA_LOG_EXPORT_SYSLOG must start with udp:// or tcp://".into())
            }
            _ => Ok(None),
        }
    }
}

fn with_syslog() -> Registry<dyn SinkKind> {
    builtin().with(&SYSLOG)
}

#[test]
fn a_third_sink_gets_its_variables_read_checked_and_described_from_its_own_module() {
    let registry = with_syslog();
    let vars = [
        ("HEADLA_LOG_EXPORT_FILE", "/tmp/x"),
        ("HEADLA_LOG_EXPORT_SYSLOG", "udp://logs.example.com:514"),
        ("HEADLA_LOG_EXPORT_SYSLOG_FACILITY", "local0"),
    ];
    let s = Settings::collect_from(&registry, env(&vars), env(&vars));
    assert_eq!(s.names_in(&registry), ["file", "syslog"]);
    assert_eq!(
        s.values("syslog").get("HEADLA_LOG_EXPORT_SYSLOG_FACILITY"),
        Some("local0")
    );
    assert_eq!(s.sinks_in(&registry).len(), 2);
    assert!(s.enabled_in(&registry));
    assert_eq!(s.check_in(&registry, &Allowed::default()), Ok(None));
    let bare = [("HEADLA_LOG_EXPORT_SYSLOG", "logs.example.com")];
    let bad = Settings::collect_from(&registry, env(&bare), env(&bare));
    assert!(bad
        .check_in(&registry, &Allowed::default())
        .unwrap_err()
        .contains("udp://"));
    // The built-in registry knows nothing of it: the settings are the same type for any set of sinks.
    assert!(!Settings::collect_from(&builtin(), env(&vars), env(&vars))
        .values("syslog")
        .get("HEADLA_LOG_EXPORT_SYSLOG")
        .is_some());
    let page = reference_page(&registry);
    assert!(
        page.contains("## syslog")
            && page.contains("`HEADLA_LOG_EXPORT_SYSLOG_FACILITY`")
            && page.contains("Each entry as a syslog message."),
        "{page}"
    );
}

#[test]
fn every_sink_names_variables_of_the_log_export_and_describes_itself() {
    let mut seen = std::collections::BTreeSet::new();
    for kind in builtin().all() {
        assert!(!kind.about().is_empty(), "{}", kind.id());
        assert!(
            !kind.options().is_empty(),
            "{} reads no variable",
            kind.id()
        );
        for o in kind.options() {
            assert!(o.key.starts_with("HEADLA_LOG_EXPORT_"), "{}", o.key);
            assert!(!o.label.is_empty());
            seen.insert(o.key);
        }
    }
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        [
            "HEADLA_LOG_EXPORT_FILE",
            "HEADLA_LOG_EXPORT_SECRET",
            "HEADLA_LOG_EXPORT_URL"
        ],
        "the three variables that work today"
    );
}
