//! The headers of a reverse proxy have one reader (issue #1858), over the real tree and on planted text.
//! Closest existing test: `limiter_calls.rs`, which looks for calls in the lines of named files; this rule reads the texts of every
//! file, because a second reader would be a new file that no list names.

use headla_arch::proxy_headers::{read_elsewhere, READER};
use headla_arch::source_scan::rust_sources;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn the_headers_of_a_proxy_are_read_in_one_place() {
    let sources = rust_sources();
    let reader = sources.iter().find(|(path, _)| path == READER);
    assert!(reader.is_some_and(|(_, text)| text.contains("\"x-forwarded-for\"")));
    assert_eq!(read_elsewhere(&sources), Vec::<String>::new());
}

#[test]
fn a_planted_second_reader_is_found_and_tests_and_other_texts_pass() {
    let found = read_elsewhere(&[
        file(READER, "const A: &str = \"forwarded\";\n"),
        file(
            "crates/api/src/a.rs",
            "// \"forwarded\" in a comment, header::FORWARDED too\nlet a = h.get(header::FORWARDED);\nlet b = h.get(\"X-Forwarded-Host\");\n\
             let c = \"forwarded to you\";\nlet d = h.get(\"x-real-ip\");\nlet e = h.get(\"Forwarded\");\n\
             #[cfg(test)]\nmod tests {\n    const F: &str = \"forwarded\";\n}\n",
        ),
        file("crates/api/tests/b.rs", "let a = \"x-forwarded-for\";\n"),
        // The constant under its bare name, imported alone or in a group; a longer name is another one.
        file(
            "crates/api/src/c.rs",
            "use axum::http::header::FORWARDED;\nuse axum::http::header::{FORWARDED, HOST};\nlet a = h.get(FORWARDED);\n\
             let b = NOT_FORWARDED;\n",
        ),
    ]);
    let a = [2, 3, 5, 6].map(|line| format!("crates/api/src/a.rs:{line}"));
    let c = [1, 2, 3].map(|line| format!("crates/api/src/c.rs:{line}"));
    assert_eq!(found, [&a[..], &c[..]].concat());
}
