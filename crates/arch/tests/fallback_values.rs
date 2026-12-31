//! Issue #1246: no test falls back to the value it expects. The rule is shown on planted text too. The closest test file,
//! `limiter_calls.rs`, checks another rule; this one needs its own planted cases.

use headla_arch::fallback_values::fallbacks_to_the_expected_value;
use headla_arch::source_scan::rust_sources;

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn no_test_falls_back_to_the_value_it_expects() {
    assert_eq!(
        fallbacks_to_the_expected_value(&rust_sources()),
        Vec::<String>::new()
    );
}

#[test]
fn a_planted_fallback_is_found_in_test_code_only() {
    let line = "let made = apply(&old).unwrap_or_else(|_| old.clone());\n";
    let split = "let made = apply(&old)\n    .unwrap_or_else(|_|\n        old.clone());\n";
    let inline = format!(
        "fn real() {{ {line} }}\n#[cfg(test)]\nmod tests {{\n    fn t() {{\n{line}    }}\n}}\n"
    );
    let sources = [
        pair("crates/a/src/x_tests.rs", line),
        pair("crates/a/tests/y.rs", split),
        pair("crates/a/src/z.rs", &inline),
        pair("crates/a/src/prod.rs", line),
        pair(
            "crates/a/src/ok_tests.rs",
            "let v = e.unwrap_or_else(|_| String::new());\nlet w = f().expect(\"works\");\n",
        ),
        pair("crates/arch/tests/planted.rs", line),
    ];
    assert_eq!(
        fallbacks_to_the_expected_value(&sources),
        vec![
            "crates/a/src/x_tests.rs:1",
            "crates/a/tests/y.rs:2",
            "crates/a/src/z.rs:6",
        ]
    );
}

// Closest test: `a_planted_fallback_is_found_in_test_code_only`; its text is ASCII only, where a byte and a character are the same.
#[test]
fn a_fallback_after_other_letters_is_named_by_its_line() {
    let text = "let greeting = \"استغرق الطلب وقتًا طويلًا. أعد المحاولة لاحقًا، été …\";\nlet other = 1;\nlet made = apply(&old).unwrap_or_else(|_| old.clone());\nlet last = 2;\n";
    let sources = [pair("crates/a/src/arabic_tests.rs", text)];
    assert_eq!(
        fallbacks_to_the_expected_value(&sources),
        vec!["crates/a/src/arabic_tests.rs:3"]
    );
}
