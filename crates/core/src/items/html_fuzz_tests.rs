//! Fuzzing of the rich text sanitiser: generated input (tags, attributes, schemes, comments, entities, NUL
//! bytes) is held to the allow list, and a second pass must change nothing. The fixed list of known ways round
//! a filter is in `html_tests.rs`.

use super::*;
use headla_testkit::hostile_html::PIECES;
use proptest::prelude::*;

/// Generated input: free text, or a run of the hostile pieces.
fn hostile() -> impl Strategy<Value = String> {
    prop_oneof![
        ".{0,120}",
        prop::collection::vec(prop::sample::select(PIECES.to_vec()), 0..40)
            .prop_map(|v| v.concat()),
    ]
}

/// What is wrong with one tag of the output (the text between `<` and `>`), or None when it is allowed.
fn tag_problem(body: &str) -> Option<String> {
    let body = body.strip_prefix('/').unwrap_or(body);
    let name: String = body
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    let attrs = &body[name.len()..];
    if !TAGS.contains(&name.as_str()) {
        return Some(format!("element {name}"));
    }
    if attrs.is_empty() {
        return None;
    }
    if name != "a" {
        return Some(format!("attribute on {name}"));
    }
    let Some(mut rest) = attrs.strip_suffix(" rel=\"noopener noreferrer\"") else {
        return Some(format!("link without rel: {attrs}"));
    };
    if let Some(r) = rest.strip_suffix(" target=\"_blank\"") {
        rest = r;
    }
    if rest.is_empty() {
        return None;
    }
    let Some(href) = rest
        .strip_prefix(" href=\"")
        .and_then(|v| v.strip_suffix('"'))
    else {
        return Some(format!("attribute on a: {rest}"));
    };
    let scheme_case = href.to_ascii_lowercase();
    if href.contains(['"', '<', '>']) || !SCHEMES.iter().any(|s| scheme_case.starts_with(s)) {
        return Some(format!("link to {href}"));
    }
    None
}

/// The first thing in the output that the sanitiser must never write, or None. Every `<` of the output
/// starts a tag, because text escapes its `<`, so the tags are checked one by one.
fn output_problem(clean: &str) -> Option<String> {
    let mut rest = clean;
    while let Some(at) = rest.find('<') {
        let after = &rest[at + 1..];
        let Some(end) = after.find('>') else {
            return Some(format!("unclosed tag in {clean}"));
        };
        if let Some(problem) = tag_problem(&after[..end]) {
            return Some(problem);
        }
        rest = &after[end + 1..];
    }
    None
}

/// The fuzz check reads a link's scheme in any case, as the allow list does, so a safe upper-case address
/// is not reported. Closest existing test: `the_sanitiser_holds_on_generated_input`, which is not extended
/// because generated input may or may not hold this exact link in a run.
#[test]
fn the_fuzz_check_allows_a_scheme_in_upper_case() {
    let clean = sanitize_html("<a href=\"HTTPS://a.example\">x</a>");
    assert!(clean.contains("HTTPS://a.example"), "{clean}");
    assert_eq!(output_problem(&clean), None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20_000))]

    /// Fuzzing (generated input, 20,000 cases per run) of the sanitiser. The known ways round a filter
    /// above are a fixed list, so they cannot find a way nobody wrote down; this test generates the input
    /// instead. It holds the output to the allow list (listed elements, no attribute but a link's safe
    /// address and its `rel`), and holds a second pass to no change. Closest existing test:
    /// `the_known_ways_round_a_filter_do_not_work`, which is not extended because its cases are written by hand.
    #[test]
    fn the_sanitiser_holds_on_generated_input(text in hostile()) {
        let clean = sanitize_html(&text);
        prop_assert_eq!(output_problem(&clean), None, "{:?} gave {:?}", text, clean);
        prop_assert_eq!(sanitize_html(&clean), clean.clone(), "a second pass changed {:?}", clean);
    }
}
