//! Key-kind rule (issue #509): no code outside the key module assumes that an item key is a number or a UUID.
//!
//! 1. Only `crates/core/src/items/key.rs` and the kinds of key (`model/key_kinds`, `query/key_kinds`, issue #976, each reading its
//!    own keys) read a key as "a number or a UUID" (`Key::parse`, `Key::from_value`). Every other place
//!    reads a key of any kind (`Key::read`, `Key::read_value`) or of one collection's kind (`KeyKind::parse`, `KeyKind::key_of`),
//!    so a link to a collection of text keys works everywhere. Both are private too; the rule names the cause when someone makes
//!    them public again.
//! 2. The facts of a kind of key (its column type, its link column, its words, the key that stands in for one not made yet) live on
//!    the kind entries of `crates/core/src/model/key_kinds/` and `crates/db/src/query/key_kinds/` ([`KIND_FOLDERS`]). A `match` with arms on `KeyKind` variants anywhere else is a
//!    hand-made list that a new ID type would have to edit; so is a test of one kind (`matches!(k, KeyKind::Uuid)`,
//!    `== KeyKind::Uuid`).
//! 3. Production code outside the key module, the ID types and the kinds of key never builds or takes apart a key of one kind (`Key::Number(`,
//!    `Key::Uuid(`, `Key::Text(`, which is also every `match` arm on a key's variant), never asks a key for its number or UUID
//!    (`.number()`, `.uuid()`), and never reads an `id` as a whole number (`["id"].as_i64()`, `id.as_i64()`): each assumes the
//!    kind of a collection's key. Tests may build a number key for a number collection. The self-test (`crates/check/`) drives
//!    demo collections whose ID types it chose itself, so it may read their ids as numbers. The files collection has a fixed
//!    number ID type (`crates/services/src/files/definition.rs`), so the files service and the thumbnail format read file ids as
//!    numbers ([`FILE_IDS`]).
//! 4. The item writes ([`ITEM_WRITES`]) read every key in the kind of its collection (`KeyKind::key_of`, `nested::related_key`), never
//!    as a key of any kind (`Key::read`, `Key::read_value`): a key a caller sends for a collection of another kind is refused at its
//!    field before any query (issue #996).

use crate::gated_code::production;

/// The one file that reads a key as a number or a UUID.
pub const KEY_FILE: &str = "crates/core/src/items/key.rs";

/// The folder of the ID types, where each kind's facts are kept.
pub const ID_TYPES: &str = "crates/core/src/model/id_types/";

/// The folders of the kinds of key (issue #976): each module reads, builds and binds the keys of its own kind.
pub const KEY_KIND_FOLDERS: [&str; 2] = [
    "crates/core/src/model/key_kinds/",
    "crates/db/src/query/key_kinds/",
];

/// The folders where the facts of a kind of key are kept: the ID types and the kinds of key.
pub const KIND_FOLDERS: [&str; 3] = [ID_TYPES, KEY_KIND_FOLDERS[0], KEY_KIND_FOLDERS[1]];

/// Is `path` in one of `folders`?
fn in_any(path: &str, folders: &[&str]) -> bool {
    folders.iter().any(|f| path.starts_with(f))
}

/// The readers that know only numbers and UUIDs.
const NUMBER_OR_UUID: [&str; 2] = ["Key::parse(", "Key::from_value"];

/// The files whose ids are numbers by definition: the files collection never has another ID type.
pub const FILE_IDS: [&str; 2] = [
    "crates/services/src/files/keep.rs",
    "admin/src/presentation/formats/thumbnail.rs",
];

/// The variants of `KeyKind`.
const VARIANTS: [&str; 3] = ["Number", "Uuid", "Text"];

/// The code of a line, without a `//` comment.
fn code(line: &str) -> &str {
    line.split("//").next().unwrap_or("")
}

/// Does the code of the line name a `KeyKind` variant with text before (trimmed) and after (trimmed) it for which `around` holds?
fn kind_named(line: &str, around: impl Fn(&str, &str) -> bool) -> bool {
    let code = code(line);
    VARIANTS.iter().any(|v| {
        let at = format!("KeyKind::{v}");
        code.match_indices(&at)
            .any(|(i, _)| around(code[..i].trim_end(), code[i + at.len()..].trim_start()))
    })
}

/// Does the line hold a `match` arm (or an arm alternative) on a `KeyKind` variant: `KeyKind::Uuid =>` or `KeyKind::Uuid |`?
fn kind_arm(line: &str) -> bool {
    kind_named(line, |_, rest| {
        rest.starts_with("=>") || (rest.starts_with('|') && !rest.starts_with("||"))
    })
}

/// Does the line test for one kind of key: `matches!(…, KeyKind::Uuid)`, `== KeyKind::Uuid`, `KeyKind::Uuid != …`?
fn kind_compared(line: &str) -> bool {
    let compared = |before: &str, after: &str| {
        [
            before.ends_with("=="),
            before.ends_with("!="),
            after.starts_with("=="),
            after.starts_with("!="),
        ]
        .contains(&true)
    };
    let code = code(line);
    kind_named(line, compared) || (code.contains("matches!(") && code.contains("KeyKind::"))
}

/// Does `code` hold `word` with no letter, digit or `_` right before it (`Key::Text` but not `SortKey::Text`)?
fn has_word(code: &str, word: &str) -> bool {
    code.match_indices(word).any(|(i, _)| {
        !code[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

/// Does the line build, take apart or read a key of one kind (rule 3)?
fn one_kind(line: &str) -> bool {
    let code = code(line);
    let variant = VARIANTS
        .iter()
        .any(|v| has_word(code, &format!("Key::{v}")));
    let parts = code.contains(".number()") || code.contains(".uuid()");
    let numeric_id = code.contains("as_i64")
        && (code.contains("\"id\"]")
            || code.contains("get(\"id\")")
            || has_word(code, "id.as_i64"));
    variant || parts || numeric_id
}

/// `path:line` of every production line outside [`KEY_FILE`], [`ID_TYPES`], `text_key.rs` and the self-test that builds a key of
/// one kind, takes one apart, reads an `id` as a number or tests for one kind of key (rule 3).
pub fn keys_built_by_kind(sources: &[(String, String)]) -> Vec<String> {
    let tests = crate::gated_code::test_only(sources);
    let mut allowed = vec![KEY_FILE, "crates/core/src/items/text_key.rs"];
    allowed.extend(FILE_IDS);
    let mut found = Vec::new();
    for (path, text) in sources.iter().filter(|(p, _)| {
        crate::gated_code::scanned(p, &tests, &allowed)
            && !p.ends_with("_tests.rs")
            && !in_any(p, &KIND_FOLDERS)
            && !p.starts_with("crates/check/")
    }) {
        for (i, line) in production(text).lines().enumerate() {
            if one_kind(line) || kind_compared(line) {
                found.push(format!("{path}:{}", i + 1));
            }
        }
    }
    found
}

/// The folder of the item writes and what their relation fields write.
pub const ITEM_WRITES: &str = "crates/services/src/items/write/";

/// `path:line` of every production line of [`ITEM_WRITES`] that reads a key of any kind (rule 4).
pub fn keys_of_any_kind_in_writes(sources: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, text) in sources
        .iter()
        .filter(|(p, _)| p.starts_with(ITEM_WRITES) && !p.ends_with("_tests.rs"))
    {
        for (i, line) in production(text).lines().enumerate() {
            if has_word(code(line), "Key::read") {
                found.push(format!("{path}:{}", i + 1));
            }
        }
    }
    found
}

/// `path:line` of every line that reads a key as a number or UUID outside [`KEY_FILE`], and of every `match` arm on a `KeyKind`
/// variant outside [`ID_TYPES`]. Test code is read too: a test that reads keys as numbers only hides a text-key case. This crate's
/// own files are not read.
pub fn keys_assumed(sources: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, text) in sources
        .iter()
        .filter(|(p, _)| !p.starts_with("crates/arch/"))
    {
        let reader_ok = path == KEY_FILE || in_any(path, &KEY_KIND_FOLDERS);
        let arm_ok = in_any(path, &KIND_FOLDERS);
        for (i, line) in text.lines().enumerate() {
            let reader = !reader_ok && NUMBER_OR_UUID.iter().any(|r| code(line).contains(r));
            if reader || (!arm_ok && kind_arm(line)) {
                found.push(format!("{path}:{}", i + 1));
            }
        }
    }
    found
}

/// `path:line` of every `match` arm on a `KeyKind` variant in the production code of [`ID_TYPES`] itself: the facts sit on each
/// type's entry, so the folder's `mod.rs` never lists the kinds either.
pub fn kinds_listed_in_id_types(sources: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, text) in sources.iter().filter(|(p, _)| p.starts_with(ID_TYPES)) {
        for (i, line) in production(text).lines().enumerate() {
            if kind_arm(line) || kind_compared(line) {
                found.push(format!("{path}:{}", i + 1));
            }
        }
    }
    found
}
