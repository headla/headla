//! Size rules over the real tree (every file at most 300 lines and opening with `//!`), and each
//! rule on a planted violation.

use headla_arch::baseline;
use headla_arch::sizes::{too_long, without_inner_doc, MAX_LINES};
use headla_arch::source_scan::rust_sources;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn every_file_is_at_most_300_lines() {
    let found = too_long(&rust_sources());
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn every_file_opens_with_a_module_doc() {
    let found = without_inner_doc(&rust_sources());
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_planted_file_over_the_limit_is_found() {
    let at_limit = format!("//! Ok.\n{}", "fn f() {}\n".repeat(MAX_LINES - 1));
    let over = format!("//! Too long.\n{}", "fn f() {}\n".repeat(MAX_LINES));
    let found = too_long(&[file("a.rs", &at_limit), file("b.rs", &over)]);
    assert_eq!(found, vec![format!("b.rs {}", MAX_LINES + 1)]);
}

#[test]
fn a_planted_file_without_a_module_doc_is_found() {
    let found = without_inner_doc(&[
        file("ok.rs", "\n//! Says what it is.\nfn f() {}\n"),
        file("plain_comment.rs", "// not a doc\nfn f() {}\n"),
        file("code_first.rs", "use std::fs;\n//! too late\n"),
        file("empty.rs", ""),
    ]);
    assert_eq!(found, vec!["plain_comment.rs", "code_first.rs", "empty.rs"]);
}

#[test]
fn a_baselined_file_that_grows_is_a_new_offender() {
    let grown = vec![format!("a.rs {}", MAX_LINES + 50)];
    let result = baseline::compare("file_size", &format!("a.rs {}\n", MAX_LINES + 1), &grown);
    let message = result.unwrap_err();
    assert!(message.contains("new offenders") && message.contains("stale entries"));
}
