//! Addresses: encoding a value for a query. Outside the browser (unit tests) the same encoding is done in Rust.

/// Percent-encode a query value (`encodeURIComponent`).
#[cfg(target_arch = "wasm32")]
pub fn encode_component(s: &str) -> String {
    String::from(js_sys::encode_uri_component(s))
}

/// Percent-encode a query value as `encodeURIComponent` does: letters, digits and `-_.!~*'()` stay, every other byte of the UTF-8
/// text is `%XX`.
#[cfg(not(target_arch = "wasm32"))]
pub fn encode_component(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) => {
                char::from(b).to_string()
            }
            b => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::encode_component;

    // No closest test: nothing tested the encoding before, because it only ran in the browser (issue #801).
    #[test]
    fn a_query_value_is_encoded_like_the_browser_does() {
        assert_eq!(encode_component("a b&c/é"), "a%20b%26c%2F%C3%A9");
        assert_eq!(encode_component("-_.!~*'()AZaz09"), "-_.!~*'()AZaz09");
        assert_eq!(encode_component("?=#+%"), "%3F%3D%23%2B%25");
    }
}
