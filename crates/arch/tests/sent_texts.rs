//! Issue #1705: no refusal puts a text the client sent into its message by itself. The closest test file, `fallback_values.rs`, checks
//! another rule. The planted messages are in `src/sent_texts_tests.rs`, where the merge gate runs them first.

use headla_arch::sent_texts::{known, sent_by_themselves};
use headla_arch::source_scan::rust_sources;

#[test]
fn a_refusal_cuts_every_text_that_was_sent() {
    assert_eq!(
        sent_by_themselves(&rust_sources(), &known()),
        Vec::<String>::new()
    );
}
