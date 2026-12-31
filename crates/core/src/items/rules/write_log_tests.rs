//! What a failed formula writes to the server log (issue #1982): one short line, whatever the item holds.
//!
//! Closest test: `write_tests::a_failing_formula_says_a_fixed_sentence_and_never_a_stored_value`, which sets up the same failing
//! formula. It cannot be extended: it reads the answer to the client, this one needs a subscriber on the log, and `write_tests.rs`
//! has no room for it under 300 lines. `headla-services` has such a capture, but `headla-core` cannot depend on it.

use super::on_write;
use super::rules_tests::{calc, coll, num};
use crate::model::types::string;
use crate::model::Field;
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex, OnceLock};
use tracing::field::{Field as LogField, Visit};
use tracing::{Dispatch, Event, Metadata, Subscriber};

/// Every field of every log line, as text, one entry per line.
struct Lines(Arc<Mutex<Vec<String>>>);

/// A second subscriber that lives as long as the tests: with only one, `tracing` asks just the first thread that reaches a log line
/// and keeps its answer, so another test's thread could turn the line off for this one.
static SECOND: OnceLock<Dispatch> = OnceLock::new();

struct Text(String);

impl Visit for Text {
    fn record_debug(&mut self, field: &LogField, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!("{}={value:?} ", field.name()));
    }
}

impl Subscriber for Lines {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &Event<'_>) {
        let mut text = Text(String::new());
        event.record(&mut text);
        if let Ok(mut lines) = self.0.lock() {
            lines.push(text.0);
        }
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

#[test]
fn a_formula_that_fails_on_a_huge_value_with_a_line_break_logs_one_short_line() {
    let c = coll(vec![
        num("a"),
        Field::new("secret", string::TYPE),
        calc("c", "days_between(secret, secret)"),
    ]);
    let big = format!("a\nforged line {}", "x".repeat(100_000));
    let item: Map<String, Value> = match json!({"a": "1", "secret": big, "c": "0"}) {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    SECOND.get_or_init(|| Dispatch::new(Lines(Arc::default())));
    let lines = Arc::new(Mutex::new(vec![]));
    let guard = tracing::subscriber::set_default(Lines(lines.clone()));
    let refused = on_write(&c, Some(&item), &Map::new(), 0);
    drop(guard);
    assert!(refused.is_err());
    let lines = lines.lock().map(|l| l.clone()).unwrap_or_default();
    assert!(
        lines.iter().any(|l| l.contains("formula or rule failed")),
        "the debug line is missing: {lines:?}"
    );
    // `days_between` repeats the raw text of its argument (up to 64 characters, line break included) in its error, so only
    // `log::safe` keeps the line to one escaped line.
    for line in &lines {
        assert!(line.len() < 1_000, "a log line of {} bytes", line.len());
        assert!(!line.contains('\n'), "a line break in {line:.200}");
    }
    let detail = lines
        .iter()
        .find(|l| l.contains("formula or rule failed"))
        .cloned()
        .unwrap_or_default();
    assert!(
        detail.contains("detail=") && detail.contains("a\\nforged line"),
        "the escaped value is missing: {detail:.300}"
    );
}
