//! Address-key rule (issue #750): every rate-limit counter of a client address is named by `headla_core::address_key`, which
//! counts an IPv6 address by its /64 prefix. A key built by hand from the address text (`format!("ip:{ip}")`) or a flood
//! guard keyed by the bare address would let an IPv6 client take a new address for every few guesses.

/// The one file that builds an address key: the home of `address_key`.
pub const ADDRESS_KEY_FILE: &str = "crates/core/src/auth/ratelimit.rs";

/// The start of an address key filled in from a value.
const HAND_KEY: &str = "ip:{";
/// A keyed rate limiter (the flood guard); its key must come from `address_key`.
const KEYED_CHECK: &str = ".check_key(";

/// A test file, which may build keys of its own to plant cases.
fn is_test(path: &str) -> bool {
    path.contains("/tests/") || path.ends_with("_tests.rs")
}

/// `path:line` of every line outside [`ADDRESS_KEY_FILE`], the tests and this crate that builds an address key by hand or
/// keys a rate limiter without `address_key`.
pub fn keys_outside_address_key(sources: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, text) in sources {
        if path == ADDRESS_KEY_FILE || path.starts_with("crates/arch/") || is_test(path) {
            continue;
        }
        for (i, line) in text.lines().enumerate() {
            let keyed = line.contains(KEYED_CHECK) && !line.contains("address_key(");
            if line.contains(HAND_KEY) || keyed {
                found.push(format!("{path}:{}", i + 1));
            }
        }
    }
    found
}
