//! Tests of the kinds of key (issue #976). Closest test: `the_kinds_and_the_time_order_of_each_type` in `id_types/mod.rs`. It
//! cannot be extended: it reads the ID types, and these tests read the kinds themselves (how a key of each is read, described and
//! stood in for, and how a kind is stored).

use super::*;
use serde_json::json;

const U: &str = "0190c0de-0000-7000-8000-000000000001";

#[test]
fn every_kind_has_one_entry_and_the_ids_are_the_stored_names() {
    assert!(shared().duplicate_ids().is_empty());
    let ids: Vec<&str> = shared().ids().collect();
    assert_eq!(ids, ["number", "uuid", "text"]);
    assert_eq!(KeyKind::default().id(), "number");
    assert_eq!(KeyKind::named("uuid").map(KeyKind::id), Some("uuid"));
    assert_eq!(KeyKind::named("text"), Some(text::kind()));
    assert_eq!(KeyKind::named("serial"), None);
}

#[test]
fn a_kind_is_stored_as_its_id_and_an_unknown_id_is_refused() {
    let uuid = uuid::kind();
    assert_eq!(serde_json::to_value(uuid).ok(), Some(json!("uuid")));
    let read: Result<KeyKind, _> = serde_json::from_value(json!("number"));
    assert_eq!(read.ok(), Some(number::kind()));
    let refused: Result<KeyKind, _> = serde_json::from_value(json!("serial"));
    assert_eq!(
        refused.err().map(|e| e.to_string()).as_deref(),
        Some("\"serial\" is not a kind of key")
    );
    assert_eq!(format!("{uuid:?}"), "KeyKind(uuid)");
    assert_ne!(uuid, number::kind());
}

#[test]
fn each_kind_reads_holds_and_describes_its_own_keys() {
    let (n, u) = (number::kind(), uuid::kind());
    let key = Key::read(U);
    assert_eq!(n.spec().read(&json!(7)), Some(Key::Number(7)));
    assert_eq!(n.spec().read(&json!("7")), None);
    assert_eq!(u.spec().read(&json!(U)), key);
    assert_eq!(u.spec().read(&json!("7")), None);
    assert_eq!(u.spec().read(&json!(7)), None);
    assert!(n.spec().holds(Key::Number(1)) && !u.spec().holds(Key::Number(1)));
    assert_eq!(key.map(KeyKind::of_key), Some(u));
    assert_eq!(KeyKind::of_key(Key::Number(3)), n);
    assert_eq!((n.described(), u.described()), ("a whole number", "a UUID"));
    // A text key (issue #509): read strictly from text that keeps its rule, never from a number or a UUID; the message says the rule.
    let t = text::kind();
    let home = Key::read("home");
    assert_eq!(t.spec().read(&json!("home")), home);
    assert_eq!(t.spec().read(&json!(U)), None);
    assert_eq!(t.spec().read(&json!("7")), None);
    assert_eq!(t.spec().read(&json!("home page")), None);
    assert!(home.is_some_and(|k| t.spec().holds(k)) && !t.spec().holds(Key::Number(1)));
    assert_eq!(home.map(KeyKind::of_key), Some(t));
    assert!(t.described().contains(crate::items::text_key::RULE));
}

// Closest test: the one above, which is about the keys a kind reads; who may give one is a rule of its own (issue #1851).
#[test]
fn only_an_administrator_gives_a_number_key_and_everyone_a_uuid_or_a_text_key() {
    let n = number::kind().spec();
    let given = |key: i64, admin: bool| {
        let why = n.may_be_given(Key::Number(key), admin);
        why.map_err(|e| e.field_errors().remove(0))
            .map_err(|e| (e.field, e.code))
    };
    let refused = |code| Err(("id".to_string(), code));
    for key in [1, 500, 9_007_199_253_740_991] {
        assert_eq!(given(key, true), Ok(()), "{key}");
        assert_eq!(given(key, false), refused("ADMINISTRATOR_ONLY"), "{key}");
    }
    for key in [i64::MIN, -1, 0, 9_007_199_253_740_992, i64::MAX] {
        assert_eq!(given(key, true), refused("INVALID_VALUE"), "{key}");
        assert_eq!(given(key, false), refused("ADMINISTRATOR_ONLY"), "{key}");
    }
    for (kind, text) in [(uuid::kind(), U), (text::kind(), "home")] {
        let key = Key::read(text).unwrap();
        assert_eq!(kind.spec().may_be_given(key, false), Ok(()), "{text}");
    }
}

#[test]
fn a_link_value_a_stand_in_and_the_key_field_follow_the_kind() {
    let (n, u) = (number::kind().spec(), uuid::kind().spec());
    assert_eq!(n.link_value(&json!("12")), Some(json!(12)));
    assert_eq!(n.link_value(&json!("twelve")), None);
    assert_eq!(u.link_value(&json!(U.to_uppercase())), Some(json!(U)));
    assert_eq!(u.link_value(&json!(12)), None);
    assert_eq!(
        (n.stand_in(), u.stand_in()),
        (json!(0), json!(::uuid::Uuid::nil().to_string()))
    );
    assert_eq!(n.field_type(), crate::model::types::integer::TYPE);
    assert_eq!(u.field_type(), crate::model::types::uuid::TYPE);
    assert!(n.counter() && !u.counter());
    let t = text::kind().spec();
    assert_eq!(t.link_value(&json!("home")), Some(json!("home")));
    assert_eq!(
        (t.link_value(&json!(12)), t.stand_in()),
        (None, json!("stand-in"))
    );
    assert_eq!(t.field_type(), crate::model::types::string::TYPE);
    assert!(!t.counter());
}

// Closest tests: the two above, which read the number and UUID kinds. They are extended by the text kind's own facts here
// (issue #509) so each stays under its subject: how a text key is read, held, described, linked and stood in for.
#[test]
fn the_text_kind_reads_holds_links_and_describes_text_keys() {
    let t = text::kind();
    let acme = Key::read("acme");
    assert_eq!(t.spec().read(&json!("acme")), acme);
    assert_eq!(t.spec().read(&json!("7")), None);
    assert_eq!(t.spec().read(&json!("a b")), None);
    assert_eq!(acme.map(KeyKind::of_key), Some(t));
    assert!(!t.spec().holds(Key::Number(1)));
    assert_eq!(t.spec().link_value(&json!("acme")), Some(json!("acme")));
    assert_eq!(t.spec().link_value(&json!(U)), None);
    assert_eq!(t.spec().stand_in(), json!("stand-in"));
    assert_eq!(t.spec().field_type(), crate::model::types::string::TYPE);
    assert!(!t.spec().counter());
    let rule = crate::items::text_key::RULE;
    assert_eq!(t.described(), format!("a text key ({rule})"));
    // A kind reads a key of its own from a value or a text, and nothing else (issue #977).
    assert_eq!(t.key_of(&json!("acme")), acme);
    assert_eq!(
        (t.parse("7"), number::kind().parse(" 7 ")),
        (None, Some(Key::Number(7)))
    );
    assert_eq!(uuid::kind().key_of(&json!("acme")), None);
}
