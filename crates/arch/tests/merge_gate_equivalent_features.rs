//! Since the merge gate tests with all features (issue #950), no line of the reviewed list of equivalent mutants
//! (`.github/mutants-equivalent.txt`) excuses a mutant because a feature is off. Such a line is found by its code,
//! a `cfg(feature` attribute over the named line or function (issue #959), never by the words of its reason. A
//! function named without a line is the one inside the `impl` or module its path names, and an attribute rustfmt
//! wraps over several lines is read whole.
//!
//! Moved from `merge_gate_equivalent_list.rs` (closest test file, with
//! `no_equivalent_mutant_is_one_the_watchdog_catches`): that file is near the 300-line limit, and its tests
//! match the seven watchdog mutants by name, while these read the code each line names.

mod equivalent_list_common;

use equivalent_list_common::behind_a_feature;
use headla_arch::source_scan::rust_sources;
use std::fs;

#[test]
fn no_equivalent_mutant_is_excused_because_a_feature_is_off() {
    let path = headla_arch::source_scan::root().join(".github/mutants-equivalent.txt");
    let list = fs::read_to_string(path).unwrap_or_default();
    assert!(
        list.contains("equivalent mutants"),
        "the equivalent list was not read"
    );
    let sources = rust_sources();
    // The line #829 had to list until #950 (`key` behind `openapi`) is found in the real tree.
    let old = "crates/wire/src/search.rs: replace key -> utoipa::openapi::schema::Schema with \
               Default::default() # x";
    assert_eq!(behind_a_feature(old, &sources), [old]);
    let by_feature = behind_a_feature(&list, &sources);
    assert!(
        by_feature.is_empty(),
        "the gate tests with --all-features (#950), so a test can catch these: {by_feature:#?}"
    );
}

fn file(path: &str, text: &str) -> (String, String) {
    (format!("crates/w/src/{path}"), text.to_string())
}

/// Methods named `m` in a free function, a gated inherent `impl`, an ungated one, a trait `impl` behind an
/// attribute rustfmt wrapped and one without it; the free namesake comes first.
const IMPLS: &str = "//! i\nstruct A;\nfn m() -> u8 {\n    0\n}\n#[cfg(feature = \"s\")]\nimpl A {\n    \
fn m(&self) -> u8 {\n        1\n    }\n}\nimpl B {\n    fn m(&self) -> u8 {\n        2\n    }\n}\n\
#[cfg(any(\n    feature = \"search-with-a-long-name\",\n    feature = \"sort-with-a-long-name\"\n))]\n\
impl<T: Clone> X<T> for A {\n    fn m(&self) -> u8 {\n        3\n    }\n}\nimpl Y for A {\n    \
fn m(&self) -> u8 {\n        4\n    }\n}\n";
/// The gated namesake first: `A::n` behind a feature, then `B::n` and a test helper `n` without one, and an item
/// under `target_feature`, which is no feature of the crate.
const FIRST: &str = "//! f\n#[cfg(feature = \"s\")]\nimpl A {\n    fn n(&self) -> u8 {\n        1\n    }\n}\n\
impl B {\n    fn n(&self) -> u8 {\n        2\n    }\n}\n#[cfg(test)]\nmod tests {\n    fn n() {}\n}\n\
#[cfg(target_feature = \"avx2\")]\nfn wide() -> u8 {\n    1\n}\n";

/// A second attribute rustfmt wraps after the feature gate (over a function and an `impl`), and two custom cfgs
/// whose names start with `feature` but are no feature of the crate.
const WRAPPED: &str = r#"//! r
#[cfg(feature = "o")]
#[allow(
    dead_code,
    unused_variables
)]
fn wrapped() -> u8 {
    1
}
#[cfg(feature = "o")]
#[allow(
    dead_code,
)]
impl W {
    fn w(&self) -> u8 {
        1
    }
}
#[cfg(featureless)]
fn f() -> u8 {
    1
}
#[cfg(feature_x)]
fn g() -> u8 {
    1
}
"#;
/// String literals over several lines that go on at column 0 inside a gated `impl` and module, then a function
/// without a feature.
const STRINGS: &str = r##"//! t
#[cfg(feature = "s")]
impl A {
    const S: &str = "one
two;
}";
    fn t(&self) -> u8 {
        1
    }
}
#[cfg(feature = "s")]
mod m {
    const S: &str = r#"a
b {"#;
    fn u() -> u8 {
        1
    }
}
fn v() -> u8 {
    2
}
"##;

/// A planted crate: a function (one with its header over several lines), an `impl` and a whole module behind a
/// feature, a file gated by an inner attribute, namesakes in other blocks, and the same code without any feature.
fn planted_sources() -> Vec<(String, String)> {
    let search = "//! s\n#[cfg(feature = \"openapi\")]\n/// Doc.\nfn key() -> u8 {\n    let n = 1;\n\n    n + 1\n}\n\
                  fn plain() -> u8 {\n    2\n}\n#[cfg(all(test, not(feature = \"slow\")))]\nconst N: u8 = 1;\n";
    vec![
        file("search.rs", search),
        file("impls.rs", IMPLS),
        file("first.rs", FIRST),
        file("wrapped.rs", WRAPPED),
        file("strings.rs", STRINGS),
        file(
            "lib.rs",
            "//! w\n#[cfg(feature = \"x\")]\n// Behind x.\npub mod extra;\nmod plain;\n",
        ),
        file("extra.rs", "//! e\nmod deep;\nfn a() -> u8 {\n    1\n}\n"),
        file("extra/deep.rs", "//! d\nfn b() -> u8 {\n    1\n}\n"),
        file("plain.rs", "//! p\nfn a() -> u8 {\n    1\n}\n"),
        file(
            "inner.rs",
            "//! n\n#![cfg(any(\n    feature = \"y\",\n    feature = \"q\"\n))]\nfn c() -> u8 {\n    1\n}\n",
        ),
        file(
            "long.rs",
            "//! l\n#[cfg(feature = \"z\")]\npub fn long(\n    a: u8,\n) -> u8 {\n    a\n}\n",
        ),
    ]
}

/// Each case of the planted crate as a list line `crates/w/src/<path><rest>`.
fn lines(cases: &[(&str, &str)]) -> Vec<String> {
    cases
        .iter()
        .map(|(path, rest)| format!("crates/w/src/{path}{rest}"))
        .collect()
}

/// The planted lines whose named code is behind a feature: (path, rest of the line).
const REFUSED: [(&str, &str); 20] = [
    (
        "search.rs:5:9",
        ": replace + with - in key # only built with openapi",
    ),
    ("search.rs:7", ": replace + with * in key # x"),
    ("search.rs", ": replace key -> u8 with 0 # x"),
    ("search.rs:13", ": replace N with 0 # x"),
    ("impls.rs:8", ": replace A::m -> u8 with 0 # x"),
    // The free `m` above it has no feature: the method of `impl A` is the one named.
    ("impls.rs", ": replace A::m -> u8 with 0 # x"),
    // Behind `cfg(any(` wrapped by rustfmt over four lines.
    (
        "impls.rs",
        ": replace <impl X<T> for A>::m -> u8 with 0 # x",
    ),
    (
        "impls.rs:23",
        ": replace <impl X for A>::m -> u8 with 0 # x",
    ),
    ("first.rs", ": replace A::n -> u8 with 0 # x"),
    ("extra.rs:4", ": replace a -> u8 with 0 # x"),
    ("extra/deep.rs:3", ": replace b -> u8 with 0 # x"),
    ("inner.rs:7", ": replace c -> u8 with 0 # x"),
    ("long.rs:6", ": replace long -> u8 with 0 # x"),
    // The second attribute is wrapped over several lines: the item is the `fn` or `impl` after it.
    ("wrapped.rs:8", ": replace wrapped -> u8 with 0 # x"),
    ("wrapped.rs:16", ": replace W::w -> u8 with 0 # x"),
    ("wrapped.rs", ": replace W::w -> u8 with 0 # x"),
    // A string line at column 0 neither ends the gated item nor opens the block around a `fn`.
    ("strings.rs:8", ": replace t -> u8 with 0 # x"),
    ("strings.rs", ": replace A::t -> u8 with 0 # x"),
    ("strings.rs:16", ": replace u -> u8 with 0 # x"),
    ("strings.rs", ": replace m::u -> u8 with 0 # x"),
];

/// The planted lines whose named code builds without a feature, or that excuse nothing.
const KEPT: [(&str, &str); 19] = [
    (
        "search.rs:10",
        ": replace plain -> u8 with 0 # the feature list says so",
    ),
    ("search.rs", ": replace plain -> u8 with 0 # a feature"),
    ("search.rs:11", ": replace plain -> u8 with 0 # x"),
    (
        "search.rs",
        ": delete field f from struct Q expression in Q::plain # x",
    ),
    ("impls.rs", ": replace m -> u8 with 0 # x"),
    ("impls.rs", ": replace B::m -> u8 with 0 # x"),
    ("impls.rs", ": replace <impl Y for A>::m -> u8 with 0 # x"),
    (
        "impls.rs:28",
        ": replace <impl Y for A>::m -> u8 with 0 # x",
    ),
    // The gated `A::n` comes first in the file: `B::n` and the test helper are other functions.
    ("first.rs", ": replace B::n -> u8 with 0 # x"),
    ("first.rs", ": replace tests::n with () # x"),
    ("first.rs", ": replace wide -> u8 with 0 # x"),
    ("plain.rs:3", ": replace a -> u8 with 0 # x"),
    ("missing.rs:1", ": replace a -> u8 with 0 # x"),
    ("search.rs", ": replace gone -> u8 with 0 # x"),
    ("search.rs:4", ": replace key -> u8 with 0"),
    // `featureless` and `feature_x` are custom cfgs, not `feature = "..."`.
    ("wrapped.rs", ": replace f -> u8 with 0 # x"),
    ("wrapped.rs:25", ": replace g -> u8 with 0 # x"),
    ("strings.rs:20", ": replace v -> u8 with 0 # x"),
    ("strings.rs", ": replace v -> u8 with 0 # x"),
];

// Closest test: `no_equivalent_mutant_is_excused_because_a_feature_is_off` above. It is not extended: it reads the
// real list and tree, where no line is behind a feature, while this case plants both (issue #959).
#[test]
fn a_line_behind_a_feature_is_found_by_its_code_not_by_the_words_of_its_reason() {
    let (refused, kept) = (lines(&REFUSED), lines(&KEPT));
    let comment = format!(
        "# {}",
        lines(&[("search.rs:4", ": replace key -> u8 with 0 # x")])[0]
    );
    let list = [&refused[..], &kept[..], &[comment]].concat().join("\n");
    let found = behind_a_feature(&list, &planted_sources());
    assert_eq!(
        found,
        refused.iter().map(String::as_str).collect::<Vec<_>>()
    );
}
