//! The merge gate reads an alias of `Result` as `Result` (issue #1149): cargo-mutants knows that type by its name only, so
//! for a function that returns `ApiResult<T>` it guessed bodies such as `ApiResult::new()`, none of which compiles. A
//! function whose body could be `Ok(())` or `Ok(true)` without a failing test then passed the gate unseen. The gate names
//! the alias `Result` in its scratch copy, and names the function as its source does in the report.
//!
//! Closest test: `a_planted_test_that_asserts_nothing_fails_the_gate_through_a_surviving_mutant` in
//! `merge_gate_planted.rs`. It cannot be extended: its crate has no alias, and that file is at the 300-line limit.

mod merge_gate_helpers;

use headla_arch::source_scan::{as_written, root};
use merge_gate_helpers::{commit, gate_in, planted, run, tools, tree, Scratch};
use std::fs;

const FAULT: &str = "//! faults\n/// A fault.\n#[derive(Debug, PartialEq)]\npub struct Fault;\n\
/// What every layer answers.\npub type Answer<T> = Result<T, Fault>;\n";
const LIB: &str = "//! planted\npub mod fault;\n";
const LIB_WITH_STORE: &str = "//! planted\npub mod fault;\npub mod store;\n";
/// Every way a return type names the alias: imported, by its path, with text that only looks like one, and in a macro,
/// which names it where it is used.
const STORE: &str = r##"//! store
use crate::fault::Answer;

/// Remove `id`. A comment that says -> Answer<()> stays as it is.
pub fn remove(ids: &mut Vec<u32>, id: u32) -> Answer<()> {
    ids.retain(|i| *i != id);
    Ok(())
}

/// Whether `id` is there.
pub fn holds(ids: &[u32], id: u32) -> crate::fault::Answer<bool> {
    let _text = "-> Answer<()>";
    let _bytes = br#"a " { -> Answer<()>"#;
    Ok(ids.contains(&id))
}

macro_rules! first {
    ($name:ident) => {
        /// The first id.
        pub fn $name(ids: &[u32]) -> Answer<u32> {
            ids.first().copied().ok_or(crate::fault::Fault)
        }
    };
}
first!(first);
"##;
const ASSERTS_NOTHING: &str = "use planted::store;\n#[test]\nfn stores() {\n    let mut ids = vec![1, 2];\n    \
let _ = store::remove(&mut ids, 1);\n    let _ = store::holds(&ids, 2);\n    let _ = store::first(&ids);\n}\n";
const CHECKS: &str = "use planted::store;\n#[test]\nfn stores() {\n    let mut ids = vec![1, 2];\n    \
assert_eq!(store::remove(&mut ids, 1), Ok(()));\n    assert_eq!(ids, [2]);\n    \
assert_eq!(store::holds(&ids, 2), Ok(true));\n    assert_eq!(store::holds(&ids, 1), Ok(false));\n    \
assert_eq!(store::first(&ids), Ok(2));\n}\n";

/// A planted crate with the alias `Answer` on `main`, whose change adds a store and the test `test`.
fn store(name: &str, test: &str) -> Scratch {
    tools();
    let start = [("src/lib.rs", LIB), ("src/fault.rs", FAULT)];
    let dir = planted(name, &start);
    let change = [
        ("src/lib.rs", LIB_WITH_STORE),
        ("src/store.rs", STORE),
        ("tests/store.rs", test),
    ];
    commit(&dir, &change, "feat: store");
    dir
}

#[test]
fn a_function_that_returns_an_alias_of_result_has_mutants_that_survive_a_test_that_asserts_nothing()
{
    let dir = store("alias-asserts-nothing", ASSERTS_NOTHING);
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 1, "{said}");
    for mutant in [
        "src/store.rs:6:5: replace remove -> Answer<()> with Ok(())",
        "src/store.rs:12:5: replace holds -> crate::fault::Answer<bool> with Ok(true)",
        "src/store.rs:12:5: replace holds -> crate::fault::Answer<bool> with Ok(false)",
    ] {
        let line = format!("survived (no test failed): {mutant}\n");
        assert!(said.contains(&line), "{mutant} is not named: {said}");
    }
    let counts = "4 mutants tried, 0 caught, 0 unviable, 0 timed out, 4 survived";
    assert!(said.contains(counts), "{said}");
}

#[test]
fn a_test_that_checks_the_answers_catches_them_and_the_tree_keeps_its_own_text() {
    let dir = store("alias-checks", CHECKS);
    let before = tree(&dir);
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 0, "{said}");
    let counts = "4 mutants tried, 4 caught, 0 unviable, 0 timed out, 0 survived";
    assert!(said.contains(counts), "{said}");
    assert_eq!(tree(&dir), before, "the gate changed the tree");
    let diff = fs::read_to_string(dir.join("out/mutants/change.diff")).unwrap_or_default();
    assert!(diff.contains("+pub fn remove("), "{diff}");
    // The copy names the alias `Result`; the architecture rules read it as the source has it, so they pass there too.
    let copies = fs::read_dir(dir.join("target")).into_iter().flatten();
    let copied: Vec<String> = copies
        .flatten()
        .filter_map(|e| fs::read_to_string(e.path().join("src/store.rs")).ok())
        .collect();
    assert_eq!(copied.len(), 1, "no scratch copy");
    let copied = copied.first().map(String::as_str).unwrap_or_default();
    assert!(
        copied.contains("-> gate_alias_Answer::Result<()>"),
        "{copied}"
    );
    let bytes = "br#\"a \" { -> Answer<()>\"#";
    assert!(copied.contains(bytes), "text is no code: {copied}");
    assert_eq!(as_written(copied), STORE);
}

/// Every other form of an alias, in a crate whose test asserts nothing. `fault.rs` has the public aliases, one of them an alias
/// of an alias and one whose first parameter is the error; `shelf.rs` and `shelf/low.rs` have private aliases of one name and
/// a private `Answer` beside the public one; `yard.rs` and `yard/far.rs` name a module that a `use`
/// brings in, by its name or by a glob, and a type parameter of `yard.rs` has the name of a private alias elsewhere.
const FORMS: [(&str, &str); 5] = [
    (
        "src/lib.rs",
        "//! planted\npub mod fault;\npub mod shelf;\npub mod yard;\n",
    ),
    (
        "src/fault.rs",
        "//! faults\n/// A fault.\n#[derive(Debug)]\npub struct Fault;\n\
/// The answer.\npub type Answer<T> = Result<T, Fault>;\n/// An alias of an alias.\npub type Reply<T> = Answer<T>;\n\
/// The error comes first.\npub type Flipped<E, T> = Result<T, E>;\n",
    ),
    (
        "src/shelf.rs",
        "//! shelf\npub mod low;\ntype Read<T> = Result<T, u8>;\ntype Answer<T> = Result<T, u16>;\n\
pub fn own() -> Read<bool> { Ok(true) }\npub fn by_self() -> self::Read<bool> { Ok(true) }\n\
pub fn hides_the_public_one() -> Answer<bool> { Ok(true) }\n",
    ),
    (
        "src/shelf/low.rs",
        "//! low\nuse crate::fault::{Answer, Flipped, Reply};\ntype Read<T> = Result<T, u32>;\n\
pub fn own() -> Read<bool> { Ok(true) }\npub fn by_super() -> super::super::fault::Answer<bool> { Ok(true) }\n\
pub fn public() -> Answer<bool> { Ok(true) }\npub fn twice() -> Reply<bool> { Ok(true) }\n\
pub fn flipped() -> Flipped<bool, bool> { Ok(true) }\npub fn any<Local>(v: Local) -> Local { v }\n\
pub mod inner {\n    type Local<T> = Result<T, u8>;\n    pub type Held<T> = Result<T, u8>;\n    \
pub fn inside() -> Local<bool> { Ok(true) }\n}\npub fn held() -> inner::Held<bool> { Ok(true) }\n",
    ),
    (
        "src/yard.rs",
        "//! yard\npub mod far;\nuse crate::{fault, shelf::{self, low as deep}};\n\
pub fn imported() -> fault::Answer<bool> { Ok(true) }\npub fn renamed() -> deep::inner::Held<bool> { Ok(true) }\n\
pub fn listed() -> shelf::low::inner::Held<bool> { Ok(true) }\npub fn kept<Read>(v: Read) -> Read { v }\n",
    ),
];
const FAR: &str = "//! far\nuse super::*;\npub fn by_glob() -> fault::Answer<bool> { shelf::own().or(Ok(true)) }\n";
const NOTHING: &str = "#[test]\nfn calls() {\n    let _ = planted::shelf::own();\n}\n";

// Closest test: the first one of this file. It is not extended: its counts are for one alias in one file, while the faults here
// come from several files that have an alias of the same name, or from a path the added module cannot write as it stands
// (issue #1202). One that does not resolve stops the gate, because its unchanged copy does not build.
#[test]
fn every_way_to_name_an_alias_is_read_and_two_files_may_have_one_of_the_same_name() {
    tools();
    let dir = planted("alias-forms", &[("src/lib.rs", "//! planted\n")]);
    commit(&dir, &FORMS, "feat: forms");
    let last = [("src/yard/far.rs", FAR), ("tests/calls.rs", NOTHING)];
    commit(&dir, &last, "test: call them");
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 1, "{said}");
    for function in [
        "src/shelf.rs:5: replace own -> Read<bool>",
        "src/shelf.rs:6: replace by_self -> self::Read<bool>",
        "src/shelf.rs:7: replace hides_the_public_one -> Answer<bool>",
        "src/shelf/low.rs:4: replace own -> Read<bool>",
        "src/shelf/low.rs:5: replace by_super -> super::super::fault::Answer<bool>",
        "src/shelf/low.rs:6: replace public -> Answer<bool>",
        "src/shelf/low.rs:7: replace twice -> Reply<bool>",
        "src/shelf/low.rs:15: replace held -> inner::Held<bool>",
        "src/yard.rs:4: replace imported -> fault::Answer<bool>",
        "src/yard.rs:5: replace renamed -> deep::inner::Held<bool>",
        "src/yard.rs:6: replace listed -> shelf::low::inner::Held<bool>",
        "src/yard/far.rs:3: replace by_glob -> fault::Answer<bool>",
    ] {
        // The column is the one in the scratch copy, whose alias has a longer name before a body on the same line.
        let (place, change) = function.split_once(": ").unwrap_or_default();
        let (start, end) = (
            format!("survived (no test failed): {place}:"),
            format!(": {change} with Ok(false)"),
        );
        let named = said.lines().any(|line| {
            let column = line
                .split_once(&start)
                .and_then(|(_, l)| l.strip_suffix(&end));
            column.is_some_and(|c| c.parse::<usize>().is_ok())
        });
        assert!(named, "{function} is not named: {said}");
    }
    // `Ok(…)` is not tried for an alias whose first parameter is the error, nor (the limit CONTRIBUTING.md states) inside a
    // module written in the file. The gate names both functions, so neither passes unseen.
    for function in ["src/shelf/low.rs:8: flipped (", "src/shelf/low.rs:13: "] {
        let line = format!("(see .github/mutants-unviable.txt): {function}");
        assert!(said.contains(&line), "{function} is not named: {said}");
    }
}

// Closest test: `a_test_that_checks_the_answers_catches_them_and_the_tree_keeps_its_own_text`, which reads a real scratch
// copy. It is not extended: here the text only looks like the gate's, which no copy holds.
#[test]
fn text_the_gate_did_not_write_is_read_as_it_is() {
    for text in [
        "fn a() -> gate_alias_: u8 = b::Result<()>;\n",
        "// gate_alias_ and gate_alias_x\n",
        "fn a() -> Answer<()> {}\n",
    ] {
        assert_eq!(as_written(text), text);
    }
}

// Closest test: `a_test_that_checks_the_answers_catches_them_and_the_tree_keeps_its_own_text`. It is not extended: its files end
// their lines with `\n` only, and the text the gate hands to the tool is what counts here, not a run of it (issue #1233).
#[test]
fn a_source_keeps_its_line_ends_and_one_function_of_the_gate_reads_them() {
    let store = STORE.replace('\n', "\r\n");
    let start = [("src/fault.rs", FAULT), ("src/store.rs", store.as_str())];
    let dir = planted("alias-line-ends", &start);
    let scripts = root().join(".github/scripts");
    let program =
        "import sys\nsys.path.insert(0, sys.argv[1])\nimport merge_gate_aliases as aliases\n\
sys.stdout.buffer.write(aliases.rewritten(['src/store.rs'])['src/store.rs'].encode())\n";
    let folder = scripts.display().to_string();
    let (code, said) = run(&dir, "python3", &["-B", "-c", program, &folder], &[]);
    assert_eq!(code, 0, "{said}");
    let text = said.split("#[allow(non_snake_case)]").next();
    let text = text.unwrap_or_default();
    assert!(
        text.contains("-> gate_alias_Answer::Result<()> {\r\n"),
        "{text:?}"
    );
    assert_eq!(
        text.matches("\r\n").count(),
        STORE.lines().count(),
        "{text:?}"
    );
    let files = fs::read_dir(&scripts).into_iter().flatten().flatten();
    let readers: Vec<String> = files
        .filter(|f| f.file_name().to_string_lossy().starts_with("merge_gate"))
        .filter(|f| fs::read_to_string(f.path()).is_ok_and(|t| t.contains(".read_bytes().decode(")))
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(readers, ["merge_gate_common.py"]);
}
