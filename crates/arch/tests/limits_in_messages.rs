//! A refusal takes the number of a limit from its constant (issue #1768): typed into the text, it stays the old one when the constant
//! changes, while `docs/limits.md` follows the constant.
//!
//! A new file: the closest test, `the_page_names_every_limit_with_the_number_of_the_code` in `limits_page.rs`, compares the page with the
//! constants and never reads the messages, and that file is near its 300 lines.

use headla_arch::limits::messages::typed_limits;
use headla_arch::source_scan::rust_sources;

#[test]
fn no_message_types_the_number_of_a_limit_its_file_checks() {
    let found = typed_limits(&rust_sources());
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn a_typed_number_is_found_and_a_message_made_from_the_constant_is_not() {
    let names = "pub const MAX_NAME: usize = 60;\npub const MAX_URL: usize = 2048;\nconst ROOM: usize = 7;\n";
    let typed = |code: &str| {
        let file = |path: &str, text: &str| (path.to_string(), text.to_string());
        typed_limits(&[
            file("crates/a/src/names.rs", names),
            file("crates/b/src/lib.rs", code),
        ])
    };
    let check = "fn f(n: usize) -> bool { n > MAX_NAME }\n";
    for text in ["At most 60 characters.", "text of at most 60, no more"] {
        let code = format!("{check}const SAID: &str = \"{text}\";\n");
        let said = format!("crates/b/src/lib.rs:2: \"{text}\" types the number of MAX_NAME");
        assert_eq!(typed(&code), [said]);
    }
    let long =
        "fn g(n: usize) -> bool { n > MAX_URL }\nconst SAID: &str = \"at most 2,048 of them\";\n";
    assert_eq!(typed(long).len(), 1);
    for fine in [
        "const SAID: &str = \"at most {MAX_NAME} characters\";\n",
        "const SAID: &str = \"at most 61 characters\";\n",
        "const SAID: &str = \"60 characters\";\n",
        "const SAID: &str = \"at most 7\";\nconst N: usize = ROOM;\n",
        "/// At most \"at most 60\" characters.\nfn h() {}\n",
        "#[cfg(test)]\nmod tests {\n    const T: &str = \"at most 60\";\n}\n",
    ] {
        assert_eq!(typed(&format!("{check}{fine}")), Vec::<String>::new());
    }
    // Another file's limit is none of this one: it does not name it.
    assert_eq!(
        typed("const SAID: &str = \"at most 60\";\n"),
        Vec::<String>::new()
    );
}
