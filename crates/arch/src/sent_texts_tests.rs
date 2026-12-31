//! The rule of issue #1705 on planted messages. The closest tests are those of `tests/fallback_values.rs`, which plant tests, not messages.

use super::*;

/// What the rule finds in `text` as a file of the API, with the list `known`.
fn in_api(text: &str, known: &str) -> Vec<String> {
    sent_by_themselves(&[("crates/api/src/a.rs".into(), text.into())], known)
}

#[test]
fn a_planted_text_in_quotes_is_found_however_it_is_given() {
    for (call, value) in [
        (r#"format!("There is no \"{name}\".")"#, "name"),
        (r#"format!("{a} and \"{}\" in {}", f(1, 2), b.c)"#, "f(1,2)"),
        (
            r#"format!("{} and \"{}\"", f([1, 2], 3), s.name)"#,
            "s.name",
        ),
        (
            r#"format!("{{x}} \"{name}\"", name = sent.trim())"#,
            "sent.trim()",
        ),
        (r#"format!("\"{KEY}.{name}\" and {b}")"#, "name"),
        (r#"format!("{name:?} is no key")"#, "name"),
        (r#"format!("\"{}\" is no key", told)"#, "told"),
        (
            r#"format!("\"{}\" is no key", retold(&name))"#,
            "retold(&name)",
        ),
        (r#"format!("\"{}\" is no key", name.told())"#, "name.told()"),
        (r#"format!("\u{2026}'{name}'")"#, "name"),
        (r#"format!("{1} and \"{0}\"", a.b, c)"#, "a.b"),
        // Issue #1794: the other quotes, a raw string, and an apostrophe, which opens no quote and closes none.
        (r#"format!("There is no `{name}`.")"#, "name"),
        (r#"format!("There is no '{name}'.")"#, "name"),
        (r#"format!("Not found:\n'{name}'")"#, "name"),
        (r#"format!("Not found:\r'{name}'")"#, "name"),
        (r#"format!("Not found:\t'{name}'")"#, "name"),
        (r#"format!("Not found:\0'{name}'")"#, "name"),
        (r##"format!(r#"There is no "{name}"."#)"##, "name"),
        (r##"format!(r#""{name}""#)"##, "name"),
        (r#"format!(r"There is no '{name}'.")"#, "name"),
        (r#"format!("{a}'s field can't be '{name}'")"#, "name"),
        (r#"format!("'{KEY}' is not 'it's {name}'")"#, "name"),
        (r#"format!("The \"it's {name}\"")"#, "name"),
        (r#"format!("\u{201c}{a}\u{201d} is \\ \"{name}\"")"#, "name"),
    ] {
        let text = format!("fn a() {{\n    b({call});\n}}\n");
        assert_eq!(
            in_api(&text, ""),
            [format!("crates/api/src/a.rs:2: {value}")]
        );
    }
}

#[test]
fn a_text_that_is_cut_known_or_not_quoted_passes() {
    for call in [
        r#"format!("There is no \"{name}\".", name = told(name))"#,
        r#"format!("{} and \"{}\"", b, headla_core::items::told(&name))"#,
        r#"format!("\"{KEY}\", \"{}\" or \"{}\"", offset::MOST_KEYS, c.spec().id())"#,
        r#"format!("At most {most} \"items\", {{\"{{name}}\"}}")"#,
        r#"format!("The roles' {a}, {b}'s {c} and \"it\" {d}, '{{x}}' {e}, `it` {f}")"#,
        r#"format!("\"\u{201c}\"")"#,
        r#"format!("`A \" in it` opens no quote {a}, nor does \"`\" {b}")"#,
        r#"format!("\"{}\", {name}", headla_core::items::told_names(&names))"#,
    ] {
        assert_eq!(in_api(call, ""), Vec::<String>::new(), "{call}");
    }
    let sent = r#"format!("There is no \"{name}\".")"#;
    let gated = format!("#[cfg(test)]\nmod tests {{\n    fn t() {{ {sent}; }}\n}}\n");
    assert_eq!(in_api(&gated, ""), Vec::<String>::new());
    // The self-test, the fakes, the tests in files of their own and an integration test write no refusal.
    for path in [
        "crates/check/src/a.rs",
        "crates/services/src/testing/a.rs",
        "crates/api/src/a_tests.rs",
        "crates/api/tests/a.rs",
    ] {
        let elsewhere = [(path.to_string(), sent.to_string())];
        assert_eq!(sent_by_themselves(&elsewhere, ""), Vec::<String>::new());
    }
}

#[test]
fn a_listed_value_passes_in_its_file_and_a_listed_value_that_is_gone_is_named() {
    let sent = r#"format!("There is no \"{name}\".")"#;
    let sent = &format!("fn a() {{ {sent} }}");
    let listed = "# a comment\n\ncrates/api/src/a.rs a: id | name # `check` was asked before\n";
    assert_eq!(
        in_api(sent, listed),
        ["crates/api/src/a.rs a: id is not there"]
    );
    let other = "crates/api/src/b.rs a: name # `check` was asked before";
    assert_eq!(
        in_api(sent, other),
        [
            "crates/api/src/a.rs:1: name",
            "crates/api/src/b.rs a: name is not there"
        ]
    );
    for wrong in [
        "crates/api/src/a.rs a: name",
        "crates/api/src/a.rs a # why",
        "crates/api/src/a.rs: name # why",
    ] {
        let said = format!("no `<file> <function>: <value> # <reason>`: {wrong}");
        assert_eq!(in_api(sent, wrong), [said]);
    }
}

// Issue #1794. The closest test is the one above, on a list for a file with one function; here the file has several.
#[test]
fn a_listed_value_passes_in_its_function_only() {
    let text = "\
fn outer<T: Fn(u8) -> u8>(a: [u8; 2], f: fn(u8)) -> String {
    fn inner() { format!(\"\\\"{name}\\\"\") }
    let made = { S { name } };
    format!(\"\\\"{name}\\\"\")
}
fn later() { format!(\"\\\"{name}\\\"\") }
trait T {
    fn bare();
    fn sized(a: [u8; 2]) { format!(\"\\\"{name}\\\"\") }
    fn last(); }
fn after() { format!(\"\\\"{name}\\\"\") }
const A: String = format!(\"\\\"{name}\\\"\");
";
    let line = |n: usize| format!("crates/api/src/a.rs:{n}: name");
    let list = |function: &str| format!("crates/api/src/a.rs {function}: name # a reason");
    // A message outside every function is listed under `-`; a method without a body holds none.
    let at = [
        ("inner", 2),
        ("outer", 4),
        ("later", 6),
        ("sized", 9),
        ("after", 11),
        ("-", 12),
    ];
    for (function, own) in at {
        let others = at.iter().map(|(_, n)| *n).filter(|n| *n != own);
        let others: Vec<String> = others.map(line).collect();
        assert_eq!(in_api(text, &list(function)), others, "{function}");
    }
}

// Issue #1794. The closest test is `a_text_that_is_cut_known_or_not_quoted_passes`: outside a refusal the same messages pass.
#[test]
fn a_refusal_cuts_a_value_without_quotes_too() {
    for (call, value) in [
        (
            r#"ApiError::not_unique(format!("A user with email {email} exists."))"#,
            "email",
        ),
        (
            r#"FieldError::new("a", &format!("At most {} of {MOST}.", x.y))"#,
            "x.y",
        ),
        (
            r#"ApiError::field(f(1), if a { format!("{}", b(2)) } else { c })"#,
            "b(2)",
        ),
        (r#"ApiError::Conflict(format!("{e}"))"#, "e"),
    ] {
        assert_eq!(
            in_api(call, ""),
            [format!("crates/api/src/a.rs:1: {value}")],
            "{call}"
        );
    }
    for call in [
        r#"ApiError::not_unique(format!("{} exists, {}.", told(email), told_each(&all)))"#,
        r#"ApiError::field("a", format!("{} of {}", all.len(), names.join(", ").len()))"#,
        // What an internal error says goes to the log only.
        r#"ApiError::internal(format!("{e}"))"#,
        r#"ApiError::Internal(format!("{e}"))"#,
        // Not part of the refusal, or no constructor.
        r#"ApiError::not_found("a"); format!("{e}")"#,
        r#"ApiError::forbidden; (format!("{e}"))"#,
        r#"Other::not_found(format!("{e}"))"#,
        r#"ApiError.not_found(format!("{e}"))"#,
    ] {
        assert_eq!(in_api(call, ""), Vec::<String>::new(), "{call}");
    }
}
