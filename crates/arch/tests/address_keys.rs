//! Address-key rule over the real tree: every rate-limit counter of a client address is named by `address_key`, so an IPv6
//! client counts by its /64 prefix everywhere (issue #750). The rule is shown on planted text too.
//!
//! Closest test: `limiter_calls.rs`, which checks three named proof files for direct limiter calls; this rule reads every
//! source file for keys built by hand, so it cannot share that file list.

use headla_arch::address_keys::{keys_outside_address_key, ADDRESS_KEY_FILE};
use headla_arch::source_scan::rust_sources;

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn every_address_counter_is_named_by_address_key() {
    assert_eq!(
        keys_outside_address_key(&rust_sources()),
        Vec::<String>::new()
    );
}

#[test]
fn planted_keys_built_by_hand_are_found() {
    let sources = [
        pair(ADDRESS_KEY_FILE, "Ok(IpAddr::V4(v4)) => format!(\"ip:{v4}\"),\n"),
        pair(
            "crates/services/src/auth/limiter.rs",
            "format!(\"{scope}:{}\", address_key(Some(ip)))\nself.flood.check_key(&ip.to_string())\n",
        ),
        pair("crates/api/src/http/middleware/limit.rs", "let k = format!(\"ip:{}\", peer);\n"),
        pair("crates/services/src/auth/limiter_tests.rs", "l.failed(&format!(\"ip:{i}\"), e).await;\n"),
        pair("crates/services/tests/auth.rs", "let k = format!(\"{s}:ip:{ip}\");\n"),
        pair("crates/services/src/ok.rs", "self.flood.check_key(&address_key(Some(ip)))\n"),
    ];
    assert_eq!(
        keys_outside_address_key(&sources),
        vec![
            "crates/services/src/auth/limiter.rs:2",
            "crates/api/src/http/middleware/limit.rs:1",
        ]
    );
}
