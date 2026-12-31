//! A list of routes comes only from the router or the OpenAPI document (issue #1374): no handler of the API writes one by hand, where
//! it goes out of date. Over the real tree and on planted text.
//!
//! Closest existing test: `model_routes.rs`, which also reads the handlers of `crates/api/src`; its rule is about what an answer is made
//! of, so this one is a rule of its own.

use headla_arch::path_lists::hand_written;
use headla_arch::source_scan::rust_sources;

#[test]
fn no_handler_holds_a_list_of_api_paths() {
    let sources = rust_sources();
    let handlers = sources
        .iter()
        .filter(|(p, _)| p.starts_with("crates/api/src/") && p.contains("handlers"))
        .count();
    assert!(handlers >= 10, "only {handlers} files with handlers");
    assert_eq!(hand_written(&sources), Vec::<String>::new());
}

/// The file `crates/api/src/system/handlers.rs` with this text, as the rule judges it.
fn faults(text: &str) -> Vec<String> {
    hand_written(&[("crates/api/src/system/handlers.rs".into(), text.into())])
}

#[test]
fn a_planted_list_of_paths_is_found_however_it_is_written() {
    for text in [
        "const ENDPOINTS: [&str; 2] = [\n    \"/items/:collection\",\n    \"/server/info\",\n];",
        "fn a() {\n    let all = vec![\"/users\", \"/roles\"];\n}",
        "fn a() { show(&[(\"/users\", 1), (\"/roles\", 2)]) }",
        "const USERS: &str = \"/users\";\npub(crate) const ROLES: &'static str = \"/roles\";\nfn a() { show([USERS, ROLES]) }",
        "static USERS: &str = \"/users\";\nfn a() { show([USERS, \"/roles\"]) }",
        // An entry may hold an array of its own, and a string or a character a bracket or a quote (issue #1449).
        "fn a() { show([(\"/users\", &[\"get\"]), (\"/roles\", &[\"get\"])]) }",
        "fn a() { show([[\"/users\", \"/roles\"], [\"/files\", \"/jobs\"]]) }",
        "fn a() { show([\"/users\", \"]\", \"/roles\"]) }",
        "fn a() { cut('\"'); show([\"/users\", \"/roles\"]) }",
    ] {
        assert_eq!(faults(text).len(), 1, "{text}");
    }
    let found = faults("\nfn a() {\n    show([\"/users\", \"/roles\"])\n}");
    let want = "crates/api/src/system/handlers.rs:3: a hand-written list of API paths";
    assert_eq!(found, [want]);
}

#[test]
fn a_route_an_address_and_other_lists_are_no_list_of_paths() {
    for text in [
        "#[utoipa::path(get, path = \"/users\", tag = \"/roles\")]\nfn a() {}",
        "fn a() { Router::new().route(\"/users\", get(b)).route(\"/roles\", get(c)) }",
        "const INFO: &str = \"/server/info\";\nfn a() { json!({\"info\": INFO, \"openapi\": \"/server/openapi\"}) }",
        "fn a() { [\"id\", \"name\"]; x[\"/users\"][\"/roles\"]; [\"/\", \"/\"] }",
        "// [\"/users\", \"/roles\"]\nfn a() {}",
        "fn a() { show([(\"/users\", &[\"get\"])]); show([\"/roles\"]) }",
        "#[cfg(test)]\nmod tests {\n    const A: [&str; 2] = [\"/users\", \"/roles\"];\n}",
    ] {
        assert_eq!(faults(text), Vec::<String>::new(), "{text}");
    }
    let list = "const A: [&str; 2] = [\"/users\", \"/roles\"];".to_string();
    let elsewhere = [
        (
            "crates/api/src/system/handlers_tests.rs".into(),
            list.clone(),
        ),
        ("crates/server/src/handlers.rs".into(), list),
    ];
    assert_eq!(hand_written(&elsewhere), Vec::<String>::new());
}
