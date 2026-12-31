//! The merge gate reaches the modules of a registry folder (issue #1159), whose `mod` lines the build script writes: an
//! untested function of an entry leaves a surviving mutant that fails the gate, and a tested one has its mutants caught.
//! A changed file that cargo-mutants does not reach fails the gate by name before anything is mutated, unless it holds no
//! function body or belongs to the tests.
//!
//! Closest test file: `merge_gate_planted.rs` (a test that asserts nothing, a new file). It cannot be extended: it is at
//! the 300-line limit, and its planted crate has no build script and no folder of entries.

mod merge_gate_helpers;

use headla_arch::source_scan::root;
use merge_gate_helpers::{commit, gate_in, planted, run, tools, write, Scratch};

const LIB: &str = "//! planted\npub mod things;\n\n/// A kind of thing.\npub trait Thing: Sync {\n    /// Twice n.\n    fn twice(&self, n: i32) -> i32;\n}\n";
/// The registry as Headla writes one: the build script lists the entries of the folder.
const THINGS: &str = "//! The things.\ninclude!(concat!(env!(\"OUT_DIR\"), \"/all_things.rs\"));\n\n/// Twice n by every thing.\npub fn all(n: i32) -> Vec<i32> {\n    entries().iter().map(|t| t.twice(n)).collect()\n}\n";
const BUILD: &str = "//! The list of the things.\nuse headla_registry_build::{run, Folder};\n\nfn main() {\n    run(&[Folder {\n        name: \"all_things\",\n        dir: \"src/things\",\n        entry_trait: \"crate::Thing\",\n        rules_trait: None,\n    }]);\n}\n";
/// An entry; `BODY` is its answer.
const ENTRY: &str = "//! An entry.\n/// The entry.\npub struct Entry;\n/// Its registration.\npub static ENTRY: Entry = Entry;\n\nimpl crate::Thing for Entry {\n    fn twice(&self, n: i32) -> i32 {\n        BODY\n    }\n}\n";
/// A tested entry `alpha` (a file) and a folder entry `beta` whose own module holds the answer, which is not tested.
const TEST: &str =
    "#[test]\nfn alpha_doubles() {\n    assert_eq!(planted::things::all(3)[0], 6);\n}\n";

/// A planted crate with the registry folder `src/things`, whose entry `alpha` is on `main`.
fn registry(name: &str) -> Scratch {
    tools();
    let build = root().join("crates/registry-build");
    let manifest = format!(
        "[package]\nname = \"planted\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[build-dependencies]\nheadla-registry-build = {{ path = {:?} }}\n",
        build.display().to_string()
    );
    let alpha = ENTRY.replace("BODY", "n");
    let files = [
        ("Cargo.toml", manifest.as_str()),
        ("build.rs", BUILD),
        ("src/lib.rs", LIB),
        ("src/things/mod.rs", THINGS),
        ("src/things/alpha.rs", alpha.as_str()),
        ("tests/things.rs", TEST),
    ];
    planted(name, &files)
}

#[test]
fn an_untested_function_of_a_registry_folder_fails_the_gate_through_a_surviving_mutant() {
    let dir = registry("registry");
    let alpha = ENTRY.replace("BODY", "n * 2");
    let beta = ENTRY.replace("BODY", "answer::twice(n)");
    let beta = beta.replace("//! An entry.\n", "//! An entry.\nmod answer;\n");
    let answer = "//! The answer.\n/// Twice n.\npub fn twice(n: i32) -> i32 {\n    n + n\n}\n";
    let change = [
        ("src/things/alpha.rs", alpha.as_str()),
        ("src/things/beta/mod.rs", beta.as_str()),
        ("src/things/beta/answer.rs", answer),
    ];
    commit(&dir, &change, "feat: beta");
    // The tree is built first in the target the gate uses, as before a merge: the list of entries made then names the
    // files of the tree, and the gate must still build the ones of its scratch copy.
    let target = dir.join("target");
    let env = [("CARGO_TARGET_DIR", target.as_path())];
    let (code, said) = run(&dir, "cargo", &["test", "--all-features"], &env);
    assert_eq!(code, 0, "{said}");
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("survived (no test failed): src/things/beta/answer.rs:4:7: replace + with"),
        "{said}"
    );
    assert!(!said.contains("src/things/alpha.rs"), "{said}");
    let caught = std::fs::read_to_string(dir.join("out/mutants/mutants.out/caught.txt"));
    let caught = caught.unwrap_or_default();
    assert!(
        caught.contains("src/things/alpha.rs:9:11: replace * with +"),
        "{caught}\n{said}"
    );
    // The checked-in registry is as it was.
    let things = std::fs::read_to_string(dir.join("src/things/mod.rs")).unwrap_or_default();
    assert_eq!(things, THINGS);
}

const LOST: &str =
    "//! Lost.\n/// Twice n.\npub fn twice(n: [i32; one()]) -> [i32; one()] {\n    [n[0] * 2]\n}\n";

#[test]
fn a_changed_file_the_tool_does_not_reach_is_named_and_fails_the_gate() {
    tools();
    let lib = "//! planted\n#[cfg(test)]\n/// Only for [the tests].\n// mod lost;\nmod support;\n";
    let dir = planted("unreached", &[("src/lib.rs", lib)]);
    // No `mod` line names these, but one has no function body (only the words of one) and the others are for tests.
    let harmless = "//! fn a() {}\n/* fn b() {} */\n/// A sign.\npub const SIGN: &str = \"fn c() { }\";\npub const QUOTE: char = '\"';\n/// A shape.\npub trait Shape {\n    /// Its sides.\n    fn sides(&self) -> [i32; size_of::<i32>()];\n}\n";
    let support =
        "//! For the tests.\nmod deeper;\n/// One.\npub fn one() -> i32 {\n    deeper::one()\n}\n";
    let deeper = "//! For the tests.\n/// One.\npub fn one() -> i32 {\n    1\n}\n";
    let change = [
        ("src/harmless.rs", harmless),
        ("src/support/mod.rs", support),
        ("src/support/deeper.rs", deeper),
    ];
    commit(&dir, &change, "feat: files without code to prove");
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 0, "{said}");
    write(&dir, &[("src/lost.rs", LOST)]);
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("**FAILED** Mutation testing") && said.contains("src/lost.rs"),
        "{said}"
    );
    for passed in ["harmless", "support", "deeper"] {
        assert!(!said.contains(passed), "{said}");
    }
}
