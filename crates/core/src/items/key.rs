//! The key of an item: a whole number in a number collection, a UUID in a UUID collection, a text key in a text collection (issue
//! #509). The API writes a number as a JSON number and the others as text; each collection's key column has its own type in the
//! database (issue #286). The text of a key names its kind: a text key never looks like a number or a UUID (`text_key.rs`).

use super::told;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::fmt;
use uuid::Uuid;

pub use super::text_key::TextKey;

/// The key of one item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    Number(i64),
    Uuid(Uuid),
    Text(TextKey),
}

/// The id of a new system row (a job, an outbox message, a session, a webhook delivery, an API token, an activity entry): a time-ordered UUID
/// (version 7) as text. Nobody sees these ids in a public address and the tables grow fastest, so their indexes stay compact. A
/// secret is never such an id: tokens and links keep full-entropy random values. A job's id is the same key written as a ULID,
/// the form the queue library reads (`repositories/jobs/outbox.rs`). Every activity entry gets one as its `key`; its counter `id`
/// stays the offset the log export resumes from, because that must follow the order of commits, which a key made in Headla before
/// the commit does not.
#[cfg(feature = "server")]
pub fn system_id() -> String {
    Key::time_ordered().to_string()
}

impl Key {
    /// A new random key (UUID version 4): the default for content, users and roles, because it shows nothing about when it was
    /// made. The one place a random key is made.
    #[cfg(feature = "server")]
    pub fn random() -> Key {
        Key::Uuid(Uuid::new_v4())
    }

    /// A new time-ordered key (UUID version 7): its first 48 bits are the time in milliseconds, so keys grow over time. Made
    /// here because PostgreSQL 16 and 17 have no `uuidv7()`. The one place a time-ordered key is made.
    #[cfg(feature = "server")]
    pub fn time_ordered() -> Key {
        Key::Uuid(Uuid::now_v7())
    }

    /// The key as the API writes it: a number, the UUID as lower-case text, or the text key.
    pub fn to_value(self) -> Value {
        match self {
            Key::Number(n) => Value::from(n),
            Key::Uuid(u) => Value::String(u.to_string()),
            Key::Text(t) => Value::String(t.to_string()),
        }
    }

    /// A number or UUID key read from a JSON value: a whole number, or text that is a UUID or a whole number. None for anything else,
    /// a text key included. Private: code outside this file reads a key of any kind ([`Key::read_value`]) or of one collection's kind
    /// (`KeyKind::key_of`), so no caller assumes a number or a UUID (issue #509, rule `arch::key_kinds`).
    fn from_value(v: &Value) -> Option<Key> {
        match v {
            Value::Number(n) => n.as_i64().map(Key::Number),
            Value::String(s) => Key::parse(s),
            _ => None,
        }
    }

    /// A number or UUID key read from text: a UUID when the text is one, else a whole number. Private, as [`Key::from_value`].
    fn parse(text: &str) -> Option<Key> {
        let text = text.trim();
        if let Ok(u) = Uuid::parse_str(text) {
            return Some(Key::Uuid(u));
        }
        text.parse::<i64>().ok().map(Key::Number)
    }

    /// A key of any kind read from text that is known to be a key (a stored key, the address of an item page): a number or a UUID
    /// as `Key::parse` reads it, else a text key (issue #509). The text of a key names its kind, so nothing is guessed.
    pub fn read(text: &str) -> Option<Key> {
        Key::parse(text).or_else(|| TextKey::new(text.trim()).map(Key::Text))
    }

    /// A key of any kind read from a JSON value that is known to be a key (a stored row, a link written by a caller), as [`Key::read`].
    pub fn read_value(v: &Value) -> Option<Key> {
        match v {
            Value::String(s) => Key::read(s),
            v => Key::from_value(v),
        }
    }

    /// The kind of the key: the kind that holds it (`KeyKind::of_key`).
    pub fn kind(self) -> crate::model::id_types::KeyKind {
        crate::model::id_types::KeyKind::of_key(self)
    }

    /// Does the key have the kind of its collection's ID type?
    pub fn is_of(self, kind: crate::model::id_types::KeyKind) -> bool {
        kind.spec().holds(self)
    }

    /// The number of a number key.
    pub fn number(self) -> Option<i64> {
        match self {
            Key::Number(n) => Some(n),
            _ => None,
        }
    }

    /// The UUID of a UUID key.
    pub fn uuid(self) -> Option<Uuid> {
        match self {
            Key::Uuid(u) => Some(u),
            _ => None,
        }
    }
}

impl Serialize for Key {
    /// A number, or the UUID as text (the same as [`Key::to_value`]).
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(s)
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Key, D::Error> {
        let v = Value::deserialize(d)?;
        Key::read_value(&v).ok_or_else(|| {
            serde::de::Error::custom("an item key is a whole number, a UUID or a text key")
        })
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Key::Number(n) => write!(f, "{n}"),
            Key::Uuid(u) => write!(f, "{u}"),
            Key::Text(t) => write!(f, "{t}"),
        }
    }
}

impl From<i64> for Key {
    fn from(n: i64) -> Key {
        Key::Number(n)
    }
}

/// The key as the API writes it (`Key::to_value`).
impl From<Key> for Value {
    fn from(k: Key) -> Value {
        k.to_value()
    }
}

/// A key of any kind read from the text of an address (`Key::read`).
impl std::str::FromStr for Key {
    type Err = String;

    fn from_str(text: &str) -> Result<Key, String> {
        Key::read(text).ok_or_else(|| format!("{text:?} is not an item key", text = told(text)))
    }
}

#[cfg(test)]
mod tests {
    use super::Key;
    use serde_json::json;

    #[test]
    fn a_number_and_a_uuid_read_and_write_as_json() {
        let u = uuid::Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001);
        assert_eq!(Key::Number(7).to_value(), json!(7));
        assert_eq!(Key::Uuid(u).to_value(), json!(u.to_string()));
        assert_eq!(Key::from_value(&json!(7)), Some(Key::Number(7)));
        assert_eq!(Key::from_value(&json!(u.to_string())), Some(Key::Uuid(u)));
        assert_eq!(Key::from_value(&json!("7")), Some(Key::Number(7)));
        assert_eq!(Key::from_value(&json!(true)), None);
        assert_eq!(Key::from_value(&json!(1.5)), None);
        assert_eq!("7".parse::<Key>(), Ok(Key::Number(7)));
        assert_eq!(u.to_string().parse::<Key>(), Ok(Key::Uuid(u)));
        let refused = "k".repeat(1_000_000).parse::<Key>().err();
        let told = format!("\"{}…\" is not an item key", "k".repeat(64));
        assert!(refused == Some(told), "not the short refusal");
        assert_eq!(serde_json::Value::from(Key::Uuid(u)), json!(u.to_string()));
        // A text key (issue #509) is written as its text; it is read back where the text is known to be a key, never by `from_value`.
        let home = Key::read_value(&json!("home"));
        assert!(matches!(home, Some(Key::Text(_))), "{home:?}");
        assert_eq!(home.map(Key::to_value), Some(json!("home")));
        assert_eq!(home.map(|k| k.to_string()).as_deref(), Some("home"));
        assert_eq!(Key::read_value(&json!(7)), Some(Key::Number(7)));
        assert_eq!(Key::read_value(&json!("home page")), None);
        assert_eq!(Key::from_value(&json!("home")), None);
        assert_eq!(serde_json::from_value::<Key>(json!("home")).ok(), home);
        // An item's `id` is its key, whatever its kind; only a number key has a number.
        let item = json!({"id": "home"})
            .as_object()
            .cloned()
            .unwrap_or_default();
        assert_eq!(crate::items::pk(&item), home);
        let numbers = (Key::Number(7).number(), Key::Uuid(u).number());
        assert_eq!(numbers, (Some(7), None));
        let (number, uuid) = (
            crate::model::key_kinds::number::kind(),
            crate::model::key_kinds::uuid::kind(),
        );
        assert!(Key::Number(7).is_of(number) && !Key::Number(7).is_of(uuid));
        assert!(Key::Uuid(u).is_of(uuid) && !Key::Uuid(u).is_of(number));
    }

    #[cfg(feature = "server")]
    #[test]
    fn new_keys_are_random_v4_or_time_ordered_v7_and_system_ids_are_v7_that_grow() {
        let version = |k: Key| k.uuid().map(|u| u.get_version_num());
        assert_eq!(version(Key::random()), Some(4));
        assert_eq!(version(Key::time_ordered()), Some(7));
        let ids: Vec<String> = (0..50).map(|_| super::system_id()).collect();
        assert!(ids
            .iter()
            .all(|id| uuid::Uuid::parse_str(id).is_ok_and(|u| u.get_version_num() == 7)));
        assert!(ids.windows(2).all(|w| w[0] < w[1]), "{ids:?}");
    }

    #[test]
    fn a_path_segment_is_a_uuid_or_a_number() {
        assert_eq!(Key::parse(" 12 "), Some(Key::Number(12)));
        assert!(matches!(
            Key::parse("0190c0de-0000-7000-8000-000000000001"),
            Some(Key::Uuid(_))
        ));
        assert_eq!(Key::parse("twelve"), None);
        // A key of any kind (issue #509): text that keeps the rule of a text key is one; "new" stays the address of the New item page.
        assert_eq!(
            Key::read("twelve").map(|k| k.to_string()).as_deref(),
            Some("twelve")
        );
        assert_eq!(Key::read(" 12 "), Some(Key::Number(12)));
        assert_eq!((Key::read("new"), Key::read("twelve!")), (None, None));
    }

    // The closest test is `a_path_segment_is_a_uuid_or_a_number` above; it reads the kind of the text, and this checks that a key
    // matches the ID type of exactly one kind of collection (issue #509).
    #[test]
    fn a_key_is_of_one_kind_only() {
        use crate::model::key_kinds::{number, text, uuid};
        let kinds = |k: Option<Key>| {
            [number::kind(), uuid::kind(), text::kind()]
                .map(|kind| k.is_some_and(|k| k.is_of(kind)))
        };
        assert_eq!(kinds(Key::parse("7")), [true, false, false]);
        assert_eq!(
            kinds(Key::parse("0190c0de-0000-7000-8000-000000000001")),
            [false, true, false]
        );
        assert_eq!(kinds(Key::read("sku-7")), [false, false, true]);
        // A collection reads a value or a text as a key only when it is a key of its own kind.
        let text = |k: Option<Key>| k.map(|k| k.to_string());
        assert_eq!(
            text(text::kind().key_of(&json!("home"))).as_deref(),
            Some("home")
        );
        assert_eq!(text(number::kind().parse(" 7 ")).as_deref(), Some("7"));
        assert_eq!(number::kind().key_of(&json!("home")), None);
        assert_eq!(uuid::kind().parse("7"), None);
        // Each key names the kind that holds it (`Key::kind`): a write reads it to tell whether a key it was given moves a counter.
        let named = |k: Option<Key>| k.map(|k| k.kind());
        assert_eq!(named(Key::parse("7")), Some(number::kind()));
        assert_eq!(
            named(Key::parse("0190c0de-0000-7000-8000-000000000001")),
            Some(uuid::kind())
        );
        assert_eq!(named(Key::read("sku-7")), Some(text::kind()));
    }
}
