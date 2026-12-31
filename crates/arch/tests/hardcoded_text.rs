//! The hard-coded text rule: the words a person reads are `t!("key")`, never a literal in a component. Each case is shown on
//! planted source, then the rule runs over the real tree with its baseline (which can only shrink).

use headla_arch::baseline;
use headla_arch::hardcoded::offenders;
use headla_arch::source_scan::files;

fn one(text: &str) -> Vec<String> {
    offenders(&[("admin/src/features/x/mod.rs".to_string(), text.to_string())])
}

#[test]
fn a_text_node_of_rsx_is_found() {
    let found = one("fn a() -> Element { rsx! { div { class: \"x\", \"Save it\" } } }");
    assert_eq!(found, vec!["admin/src/features/x/mod.rs: Save it"]);
}

#[test]
fn an_attribute_that_holds_words_is_found_and_one_that_does_not_is_not() {
    assert_eq!(
        one("fn a() { Field { label: \"Name\", testid: \"name-box\", class: \"btn btn-default\" } }").len(),
        1
    );
    assert!(one(
        "fn a() { rsx! { div { class: \"btn btn-default\", \"data-testid\": \"save\" } } }"
    )
    .is_empty());
}

#[test]
fn a_sentence_is_found_wherever_it_is() {
    assert_eq!(
        one("fn a() -> String { format!(\"{n} items deleted\") }").len(),
        1
    );
    assert_eq!(
        one("fn a() -> String { \"Nothing here yet.\".into() }").len(),
        1
    );
}

#[test]
fn a_message_key_an_id_a_comment_and_a_test_are_not() {
    assert!(one("fn a() { rsx! { span { {t!(\"shell-header-title\")} } } }").is_empty());
    assert!(one("fn a() { let k = \"new-role\"; } // \"Hello there\"").is_empty());
    assert!(
        one("fn a() {}\n#[cfg(test)]\nmod tests { fn t() { let x = \"Hello there\"; } }")
            .is_empty()
    );
    assert!(one("fn a() { rsx! { div { class: if on { \"on\" } else { \"off\" } } } }").is_empty());
}

// The closest test is the one above; it shows what is no text for the reader, this one that a character of several bytes, alone in quotes,
// does not stop the scan: the text after it is still found.
#[test]
fn a_character_of_several_bytes_is_passed_over_and_the_text_after_it_is_found() {
    for mark in ["…", "؟", "a", "\\n"] {
        let text =
            format!("fn a(s: &str) {{ s.ends_with(['{mark}', '.']); }} fn b() -> String {{ \"Nothing here yet.\".into() }}");
        assert_eq!(
            one(&text),
            vec!["admin/src/features/x/mod.rs: Nothing here yet."],
            "{mark}"
        );
    }
    // The scan also looks 300 bytes back from a text for its attribute: that place may lie inside a character (issue #1740).
    for pad in ["", "a", "aa"] {
        let marks = format!("{pad}{}", "—".repeat(200));
        let text = format!("fn a() {{ x('{marks}'); }} fn b() {{ rsx! {{ div {{ title: if on {{ \"Shown\" }} else {{ \"Hidden\" }} }} }} }}");
        assert_eq!(one(&text).len(), 2, "{pad:?}");
    }
}

// The closest test is the one above, about one text after a character; this one is about where each string, character and comment ends, so
// texts stand right behind each other and none of a comment is read.
#[test]
fn the_scan_finds_the_end_of_every_string_character_and_comment() {
    let source = [
        r#"// A "No first""#,
        r#"fn a() { x("One here""Two here"); /* "No second"*/"Three here"; ['…'"Four here"]; ['"'];"#,
        r#""Fi\"ve here"; b::<'c>("Six here"); } // "No third"#,
    ]
    .join("\n");
    let found = one(&source);
    let texts: Vec<&str> = found
        .iter()
        .filter_map(|f| f.strip_prefix("admin/src/features/x/mod.rs: "))
        .collect();
    assert_eq!(
        texts,
        [
            r#"Fi\"ve here"#,
            "Four here",
            "One here",
            "Six here",
            "Three here",
            "Two here"
        ]
    );
    assert_eq!(
        one("fn a() { \"Open to the end"),
        ["admin/src/features/x/mod.rs: Open to the end"]
    );
}

#[test]
fn the_folders_that_hold_no_reader_text_are_skipped() {
    let text = "fn a() -> String { \"Hello there\".into() }".to_string();
    for path in [
        "admin/src/i18n/x.rs",
        "admin/src/platform/x.rs",
        "admin/src/features/gallery/x.rs",
        "admin/src/a_tests.rs",
    ] {
        assert!(
            offenders(&[(path.to_string(), text.clone())]).is_empty(),
            "{path}"
        );
    }
}

#[test]
fn the_admin_has_no_hard_coded_text_beyond_its_baseline() {
    let found = offenders(&files("admin/src", &["rs"]));
    if let Err(e) = baseline::verify("hardcoded-text", &found) {
        panic!("{e}");
    }
}
