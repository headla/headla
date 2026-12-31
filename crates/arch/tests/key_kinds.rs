//! Key-kind rule over the real tree and on planted text (issue #509): no code assumes an item key is a number or a UUID. Closest
//! existing test: `address_keys.rs`, which also bans one way of building a value outside its home file; this rule has other files,
//! other text and a second ban (a `match` on the kinds), so it gets a file of its own.

use headla_arch::key_kinds::{
    keys_assumed, keys_built_by_kind, keys_of_any_kind_in_writes, kinds_listed_in_id_types,
    ID_TYPES, ITEM_WRITES, KEY_FILE, KEY_KIND_FOLDERS,
};
use headla_arch::source_scan::rust_sources;

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn no_code_assumes_a_key_is_a_number_or_a_uuid() {
    let tree = rust_sources();
    assert!(
        tree.iter().any(|(p, _)| p == KEY_FILE),
        "the scan does not read {KEY_FILE}"
    );
    assert_eq!(keys_assumed(&tree), Vec::<String>::new());
    assert_eq!(kinds_listed_in_id_types(&tree), Vec::<String>::new());
    assert_eq!(keys_built_by_kind(&tree), Vec::<String>::new());
    assert!(tree.iter().any(|(p, _)| p.starts_with(ITEM_WRITES)));
    assert_eq!(keys_of_any_kind_in_writes(&tree), Vec::<String>::new());
}

// The closest test is `a_planted_key_of_one_kind_or_a_numeric_id_is_found` below; its planted files are for rule 3, and reading a key of
// any kind is allowed in all of them, so rule 4 (issue #996) has planted files of its own.
#[test]
fn a_planted_key_of_any_kind_in_an_item_write_is_found() {
    let planted = "// Key::read_value(v)\nlet a = Key::read_value(v);\nlet b = kind.key_of(v);\nrow.and_then(Key::read);\n";
    let sources = [
        pair(&format!("{ITEM_WRITES}links.rs"), planted),
        pair(&format!("{ITEM_WRITES}links_tests.rs"), planted),
        pair("crates/services/src/items/read/expand.rs", planted),
    ];
    assert_eq!(
        keys_of_any_kind_in_writes(&sources),
        [
            format!("{ITEM_WRITES}links.rs:2"),
            format!("{ITEM_WRITES}links.rs:4")
        ]
    );
}

// Extends `a_planted_number_reader_and_a_planted_list_of_kinds_are_found` in spirit, but the planted files differ: this ban
// reads production code only (a test may build a number key for a number collection) and has its own exceptions.
#[test]
fn a_planted_key_of_one_kind_or_a_numeric_id_is_found() {
    let sources = [
        pair(KEY_FILE, "Key::Number(n) => Value::from(n),\n"),
        pair(
            "crates/db/src/query/key.rs",
            concat!(
                "Key::Uuid(u) => cast(u),\n",
                "let k = Key::Number(7);\n",
                "let n = key.number();\n",
                "let v = row[\"id\"].as_i64();\n",
                "if matches!(kind, KeyKind::Uuid) {}\n",
                "if kind == KeyKind::Text {}\n",
                "let s = SortKey::Text(t); let id = key.to_string();\n",
                "#[cfg(test)]\nmod t { fn f() { Key::Number(1) } }\n",
            ),
        ),
        pair("admin/src/x.rs", "let id = row.get(\"id\").and_then(Value::as_i64);\nids.iter().map(|id| id.as_i64());\n"),
        pair("crates/services/tests/x.rs", "let k = Key::Number(1);\n"),
        pair("crates/services/src/x_tests.rs", "let k = Key::Number(1);\n"),
        pair(&format!("{ID_TYPES}number.rs"), "matches!(k, KeyKind::Number)\n"),
        // A kind of key builds and binds its own keys (issue #976).
        pair(&format!("{}number.rs", KEY_KIND_FOLDERS[1]), "key.number().map(Expr::val)\n"),
    ];
    assert_eq!(
        keys_built_by_kind(&sources),
        [
            "crates/db/src/query/key.rs:1",
            "crates/db/src/query/key.rs:2",
            "crates/db/src/query/key.rs:3",
            "crates/db/src/query/key.rs:4",
            "crates/db/src/query/key.rs:5",
            "crates/db/src/query/key.rs:6",
            "admin/src/x.rs:1",
            "admin/src/x.rs:2",
        ]
    );
}

#[test]
fn a_planted_number_reader_and_a_planted_list_of_kinds_are_found() {
    let id_types_mod = format!("{ID_TYPES}mod.rs");
    let sources = [
        // The home file may read numbers and UUIDs.
        pair(KEY_FILE, "fn read(t: &str) { Key::parse(t) }\n"),
        // So may a kind of key read its own keys (issue #976).
        pair(&format!("{}uuid.rs", KEY_KIND_FOLDERS[0]), "v.as_str().and_then(Key::parse)\n"),
        pair(
            "admin/src/features/items/pages/item/values.rs",
            "let k = Key::parse(text);\n// Key::parse( only in a comment\nlet v = headla_core::Key::from_value(&v);\n",
        ),
        pair(
            "crates/db/src/query/key.rs",
            "match kind {\n    KeyKind::Number => \"bigserial\",\n    KeyKind::Uuid | KeyKind::Text => \"text\",\n}\nif a == KeyKind::Uuid || b {}\n",
        ),
        // An ID type module may name its own kind, but the folder's mod.rs may not list the kinds.
        pair(&format!("{ID_TYPES}text.rs"), "fn key_kind(&self) -> KeyKind {\n    KeyKind::Text\n}\n"),
        pair(&id_types_mod, "match self {\n    KeyKind::Text => 1,\n}\n#[cfg(test)]\nmod t { fn f() { match k { KeyKind::Text => 1 } } }\nself.key_kind() == KeyKind::Number\n"),
    ];
    assert_eq!(
        keys_assumed(&sources),
        [
            "admin/src/features/items/pages/item/values.rs:1",
            "admin/src/features/items/pages/item/values.rs:3",
            "crates/db/src/query/key.rs:2",
            "crates/db/src/query/key.rs:3",
        ]
    );
    assert_eq!(
        kinds_listed_in_id_types(&sources),
        [format!("{id_types_mod}:2"), format!("{id_types_mod}:6")]
    );
}
