//! What the log says of a field of one of Headla's own collections, in words of the admin: its name ("Events") and the values that are keys
//! ("created"). The schema names the fields of the project's collections only, so without a line here a field reads as its key made into a
//! title, in English in every language (issue #1740).

use super::details::changes_with;
use crate::app::state::Schema;
use crate::components::data_table::Change;
use crate::features::automations::events_text;
use crate::i18n::{key, text};
use headla_wire::activity::Entry;
use serde_json::Value;

/// A collection of Headla, a field of its entries, and the message that names the field.
const FIELDS: [(&str, &str, &str); 6] = [
    ("webhooks", "name", key!("common-name")),
    ("webhooks", "url", key!("activity-activity-field-url")),
    (
        "webhooks",
        "collections",
        key!("automations-form-collections"),
    ),
    ("webhooks", "events", key!("automations-form-events")),
    (
        "webhooks",
        "enabled",
        key!("activity-activity-field-enabled"),
    ),
    ("webhooks", "secret", key!("activity-activity-field-secret")),
];

/// The name of a field in the language of the admin; None for a field that has no line.
fn name(collection: &str, field: &str) -> Option<String> {
    FIELDS
        .iter()
        .find(|(c, f, _)| (*c, *f) == (collection, field))
        .map(|(_, _, message)| text(message, &[]))
}

/// The words of a value that is a key or a list of keys; None for a value that reads as it is.
fn value(collection: &str, field: &str, v: &Value) -> Option<String> {
    let events = match (collection, field, v) {
        // The log never holds the key itself, only that a new one was made.
        ("webhooks", "secret", Value::String(done)) if done == "renewed" => {
            return Some(text(key!("activity-activity-value-renewed"), &[]));
        }
        ("webhooks", "events", Value::Array(events)) => events,
        _ => return None,
    };
    let events: Vec<String> = events
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    (!events.is_empty()).then(|| events_text(&events))
}

/// The changed fields of an entry, named and written in words.
pub fn changes(a: &Entry, schema: Option<&Schema>) -> Vec<Change> {
    let info = schema.and_then(|s| s.collection(&a.collection));
    let own = |field: &str, v: &Value| value(&a.collection, field, v);
    let mut all = changes_with(&a.before, &a.after, info, &own);
    for c in &mut all {
        c.name = name(&a.collection, &c.field);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(collection: &str) -> Entry {
        let after = json!({"name": "Build", "url": "https://example.com", "events": ["created", "updated", "deleted"], "enabled": true});
        Entry {
            id: 1,
            action: "create".into(),
            user: None,
            timestamp: "2026-11-24T09:30:15Z".into(),
            collection: collection.into(),
            item: "w1".into(),
            ip_address: None,
            user_agent: None,
            request_id: None,
            before: None,
            after: after.as_object().cloned(),
        }
    }

    /// The name and the new value of each change of an entry of `collection`, in the language `tag`.
    fn said(tag: &str, collection: &str) -> Vec<(String, Option<String>, String)> {
        crate::i18n::set_language(tag);
        let all = changes(&entry(collection), None);
        crate::i18n::set_language("en");
        all.into_iter()
            .map(|c| (c.field, c.name, c.after))
            .collect()
    }

    // Closest test: `changes_pair_the_values_before_and_after` (`details_tests.rs`), whose fields belong to no collection of Headla.
    #[test]
    fn a_webhook_reads_in_words_in_the_language_of_the_admin() {
        let row = |f: &str, n: &str, v: &str| (f.to_string(), Some(n.to_string()), v.to_string());
        assert_eq!(
            said("en", "webhooks"),
            [
                row("name", "Name", "Build"),
                row("url", "URL", "https://example.com"),
                row("events", "Events", "Created, Updated, Deleted"),
                row("enabled", "Enabled", "Yes"),
            ]
        );
        assert_eq!(
            said("ar", "webhooks"),
            [
                row("name", "الاسم", "Build"),
                row("url", "عنوان URL", "https://example.com"),
                row("events", "الأحداث", "أُنشئ, تم التحديث, محذوف"),
                row("enabled", "مفعّل", "نعم"),
            ]
        );
    }

    /// Every field that `crates/services/src/automations/webhooks.rs` writes to the log: those of `summary`, and `secret` of a renewed key.
    #[test]
    fn every_field_the_log_holds_of_a_webhook_has_a_name_in_each_language() {
        for tag in ["en", "ar"] {
            crate::i18n::set_language(tag);
            let fields = ["name", "url", "collections", "events", "enabled", "secret"];
            let unnamed = fields.map(|f| name("webhooks", f).filter(|n| !n.is_empty()).is_none());
            let renewed = value("webhooks", "secret", &json!("renewed"));
            let name = name("webhooks", "secret");
            crate::i18n::set_language("en");
            assert_eq!(unnamed, [false; 6], "{tag}: {fields:?}");
            let (name, renewed) = (name.unwrap_or_default(), renewed.unwrap_or_default());
            let want = match tag {
                "en" => ("Signing key", "Renewed"),
                _ => ("مفتاح التوقيع", "مُجدَّد"),
            };
            assert_eq!((name.as_str(), renewed.as_str()), want, "{tag}");
        }
        // Any other text reads as it is, and so does the field of another collection.
        assert_eq!(value("webhooks", "secret", &json!("other")), None);
        assert_eq!(value("notes", "secret", &json!("renewed")), None);
    }

    #[test]
    fn a_field_of_the_projects_own_collection_is_not_renamed() {
        let all = said("en", "articles");
        assert!(all.iter().all(|(_, name, _)| name.is_none()), "{all:?}");
        assert_eq!(all[2].2, "created, updated, deleted");
    }
}
