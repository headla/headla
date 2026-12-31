//! A self-test step reloads the page only through `Admin::reload` (issues #1837, #1922). A wait for something the old page shows too
//! ends on the old page until the reload commits. Closest existing test: `no_driver_script_uses_an_element_it_did_not_check`
//! in `driver_lookups.rs` is the same kind of source rule over the driver; this one reads the steps, so it is its own.

use headla_arch::source_scan::files;

/// Every way a step can reload the page itself: the script forms, the chromiumoxide call and a jump of zero in the history.
/// They are matched after all whitespace is removed, so a chain that rustfmt breaks over lines is found too.
const CALLS: [&str; 6] = [
    "location.reload(",
    "location['reload']",
    "location[\"reload\"]",
    "location[\\\"reload\\\"]",
    "page.reload(",
    "history.go(0)",
];

/// The steps that may call it themselves: the file, the function that holds the calls, and how many calls.
/// `first_paint` must see the boot loader of the new page.
const OWN: [(&str, &str, usize); 1] = [(
    "crates/check/src/steps/users/theme.rs",
    "async fn first_paint",
    1,
)];

fn count(text: &str) -> usize {
    let flat: String = text.split_whitespace().collect();
    CALLS.iter().map(|c| flat.matches(c).count()).sum()
}

/// The text of the function that starts at `head`, up to its closing brace at the start of a line or the next item that starts a line.
fn body<'a>(text: &'a str, head: &str) -> &'a str {
    let Some(start) = text.find(head) else {
        return "";
    };
    let rest = &text[start + head.len()..];
    let end = ["\n}", "\nasync fn ", "\nfn ", "\npub"]
        .iter()
        .filter_map(|n| rest.find(n))
        .min()
        .unwrap_or(rest.len());
    &rest[..end]
}

/// `path` and what is wrong, for each file whose calls are not exactly the allowed ones in the allowed function.
fn stray(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter_map(|(path, text)| {
            let found = count(text);
            let (inside, own) = OWN
                .iter()
                .find(|(p, _, _)| path.ends_with(p))
                .map_or((0, 0), |(_, f, n)| (count(body(text, f)), *n));
            (found != own || inside != own).then(|| {
                format!("{path}: {found} calls, {inside} in the allowed function, {own} allowed")
            })
        })
        .collect()
}

#[test]
fn no_step_reloads_the_page_outside_the_helper() {
    let sources = files("crates/check/src/steps", &["rs"]);
    assert!(
        sources.iter().any(|(p, _)| p.ends_with("users/theme.rs")),
        "the steps were not read"
    );
    assert_eq!(stray(&sources), Vec::<String>::new());
}

#[test]
fn a_call_beyond_the_allowed_ones_is_found_and_the_allowed_one_is_not() {
    let list = |p: &str, t: &str| vec![(p.to_string(), t.to_string())];
    let theme = "crates/check/src/steps/users/theme.rs";
    let (first, other) = (
        "async fn first_paint(a: &Admin) {\n",
        "}\nasync fn custom(a: &Admin) {\n",
    );
    let call = "location.reload()";
    // Every form is refused in a file with no allowance.
    for form in [
        "location.reload()",
        "location.reload(true)",
        "location['reload']()",
        "location[\"reload\"]()",
        "a.page.reload()",
        "a.page\n        .reload()\n        .await",
        "a.eval(\"location[\\\"reload\\\"]()\")",
        "history.go(0)",
    ] {
        assert_eq!(stray(&list("x/steps/a.rs", form)).len(), 1, "{form}");
    }
    assert_eq!(
        stray(&list("crates/check/src/steps/a.rs", "reload()")).len(),
        0
    );
    // The one allowed call stands in `first_paint`.
    assert_eq!(
        stray(&list(theme, &format!("{first}{call}\n{other}"))).len(),
        0
    );
    // A second call in the file is found.
    assert_eq!(
        stray(&list(theme, &format!("{first}{call}\n{call}\n{other}"))).len(),
        1
    );
    // The count stays 1 when the call moves to another function: found.
    assert_eq!(
        stray(&list(theme, &format!("{first}\n{other}{call}\n"))).len(),
        1
    );
}

#[test]
fn a_call_in_a_later_function_with_a_visibility_is_not_the_allowed_one() {
    let theme = "crates/check/src/steps/users/theme.rs";
    let text = "async fn first_paint(a: &Admin) {\n    a.eval(\"1\");\n}\npub(crate) async fn themes(a: &Admin) {\n    location.reload();\n}\n";
    assert_eq!(stray(&[(theme.to_string(), text.to_string())]).len(), 1);
    let ok = "async fn first_paint(a: &Admin) {\n    location.reload();\n}\npub(crate) async fn themes(a: &Admin) {}\n";
    assert_eq!(stray(&[(theme.to_string(), ok.to_string())]).len(), 0);
}
