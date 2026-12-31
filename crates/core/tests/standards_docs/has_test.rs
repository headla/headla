//! Is a name in the evidence of a standards document a test? A helper that a test calls proves nothing by itself, so it does not count.

/// Does `sources` hold a function `name` with a test attribute (`#[test]` or `#[tokio::test…]`) right above it?
pub fn has_test(sources: &str, name: &str) -> bool {
    sources
        .match_indices(&format!("fn {name}("))
        .any(|(at, _)| {
            sources[..at]
                .rsplit('\n')
                .skip(1)
                .map(str::trim_start)
                .take_while(|l| l.starts_with('#') || l.starts_with("//"))
                .any(|l| l == "#[test]" || l.starts_with("#[tokio::test"))
        })
}

#[test]
fn only_a_function_with_a_test_attribute_is_a_test() {
    let sources = "#[test]\nfn plain() {}\n\n#[tokio::test(flavor = \"multi_thread\")]\n#[ignore]\nasync fn waits() {}\n\
                   fn helper() {}\n// #[test]\nfn told() {}\n    #[test]\n    // why\n    fn inside() {}\n";
    for name in ["plain", "waits", "inside"] {
        assert!(has_test(sources, name), "{name}");
    }
    for name in ["helper", "told", "missing"] {
        assert!(!has_test(sources, name), "{name}");
    }
}
