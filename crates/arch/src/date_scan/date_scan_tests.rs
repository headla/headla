//! Tests of the date scan: it follows a date under any name, and an isolated one passes.

use super::*;

fn formatters() -> Vec<String> {
    [
        "time",
        "time_halves",
        "exact_moment",
        "full",
        "exact",
        "formatted",
    ]
    .map(String::from)
    .to_vec()
}

fn scan(code: &str) -> Vec<String> {
    plain_dates(code, &formatters(), &[], &[], &[])
}

#[test]
fn a_date_drawn_plain_fails_under_any_variable_name() {
    for name in ["at", "last", "stamp_text"] {
        let code = format!(
            "fn row(s: &str) {{\n    let {name} = dates::time(s, &env()).unwrap_or_default();\n    rsx! {{ span {{ \"{{{name}}}\" }} }}\n}}"
        );
        assert_eq!(scan(&code).len(), 1, "{name}: {:?}", scan(&code));
    }
    let pair =
        "let seen = dates::full(s).unwrap_or_default();\nlet details = vec![(t!(\"a\"), seen)];";
    assert_eq!(scan(pair).len(), 1, "a value of a pair");
    let direct = "rsx! { span { \"{dates::time(s, &env()).unwrap_or_default()}\" } }";
    assert_eq!(scan(direct).len(), 1, "inside the string");
}

#[test]
fn one_isolated_date_does_not_hide_a_plain_one_beside_it() {
    let code = "let a = dates::time(s, &env());\nlet b = dates::full(s);\nlet v = vec![(t!(\"x\"), isolate(&a)), (t!(\"y\"), b)];";
    let found = scan(code);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("`b`"), "{found:?}");
}

#[test]
fn isolated_dates_and_dates_that_are_not_drawn_pass() {
    let good = "let a = dates::time(s, &env()).map_or_else(String::new, |w| isolate(&w));\nlet b = dates::full(s);\nlet c = vec![(t!(\"x\"), isolate(&b)), (t!(\"y\"), a)];\nrsx! { MomentText { first: day } }\nreturn export(b);";
    assert_eq!(scan(good), Vec::<String>::new());
    let tooltip = "let tip = dates::full(s);\nRow { text: vec![tip.clone()], title: tip }";
    assert_eq!(scan(tooltip), Vec::<String>::new());
    let wrapped = "date_cell(c, |s| formatted(s, style, c.env))";
    assert_eq!(scan(wrapped), Vec::<String>::new());
}

#[test]
fn a_formatter_imported_by_name_and_a_wrapper_are_followed() {
    let imported = "use crate::i18n::dates::formatted;\nlet shown = formatted(s, style, env);\nrsx! { span { \"{shown}\" } }";
    assert_eq!(scan(imported).len(), 1);
    let own = "fn formatted(x: u8) {}\nlet shown = formatted(1);\nrsx! { span { \"{shown}\" } }";
    assert!(
        scan(own).is_empty(),
        "a function of its own with the name of a formatter is no date"
    );
    let wrapper = "fn when(a: &str) -> String {\n    dates::full(a).unwrap_or_default()\n}\nrsx! { span { \"{when(a)}\" } }";
    let (found, _) = functions_of_kind(wrapper, &formatters(), &[], &[]);
    assert_eq!(found, ["when"]);
    assert_eq!(
        plain_dates(wrapper, &formatters(), &found, &[], &[]).len(),
        1
    );
}

#[test]
fn a_function_that_isolates_is_an_isolator_and_not_a_wrapper() {
    let code = "fn apart(t: String) -> String {\n    isolate(&t)\n}\nfn log_time(a: &str) -> String {\n    isolate(&dates::time(a, &env()).unwrap_or_default())\n}";
    let (wrappers, isolators) = functions_of_kind(code, &formatters(), &[], &[]);
    assert_eq!(
        (wrappers, isolators),
        (vec![], vec!["apart".to_string(), "log_time".to_string()])
    );
}

#[test]
fn the_formatters_are_read_from_the_dates_source() {
    let source = "pub fn time(a: u8) {}\n    pub fn from_name(n: &str) {}\npub fn relative() {}\npub fn exact_text() {}\nfn halves() {}";
    assert_eq!(zone_formatters(source), ["time", "exact_text"]);
}

#[test]
fn the_value_of_an_else_block_or_a_match_arm_is_returned_not_drawn() {
    let code = "fn t(s: &str) -> Option<String> {\n    if a {\n        relative(s)\n    } else {\n        formatted(s, style, env)\n    }\n}\nlet x = match k {\n    1 => { dates::time(s, &env()) }\n    _ => None,\n};";
    assert_eq!(scan(code), Vec::<String>::new());
    assert_eq!(
        scan("rsx! { span { {dates::time(s, &env()).unwrap_or_default()} } }").len(),
        1
    );
}

#[test]
fn a_date_handed_to_a_parameter_that_draws_it_plain_is_found() {
    let callee = "fn panel(label: String, when: String) -> Vec<(String, String)> {\n    vec![(label, when)]\n}";
    let params = plain_params(callee, &[]);
    assert_eq!(
        params,
        [("panel".to_string(), 1)],
        "the label is not drawn as a value"
    );
    let caller =
        "use crate::panel;\nlet seen = dates::full(s).unwrap_or_default();\nlet rows = panel(l, seen.clone());";
    let found = plain_dates(caller, &formatters(), &[], &[], &params);
    assert_eq!(found.len(), 1, "{found:?}");
    let safe =
        "use crate::panel;\nlet seen = dates::full(s).unwrap_or_default();\nlet rows = panel(l, isolate(&seen));";
    assert_eq!(
        plain_dates(safe, &formatters(), &[], &[], &params),
        Vec::<String>::new()
    );
    let own_text = "use crate::panel;\nlet rows = panel(l, name);";
    assert_eq!(
        plain_dates(own_text, &formatters(), &[], &[], &params),
        Vec::<String>::new()
    );
}

#[test]
fn a_call_is_found_with_its_path_and_the_calls_after_it() {
    let found = |code: &'static str, formatter: bool| -> Vec<&'static str> {
        let places = calls(code, "time", formatter);
        places
            .into_iter()
            .map(|(from, to)| &code[from..to])
            .collect()
    };
    let chain = "time(s, (1, 2)).unwrap_or_default().trim(a(b))";
    assert_eq!(
        found(
            "let a = (0) + time(s, (1, 2)).unwrap_or_default().trim(a(b)); f(x)",
            true
        ),
        [chain]
    );
    assert_eq!(found("time(s).len + f(x)", true), ["time(s)"]);
    assert_eq!(found("(dates::time(s))", true), ["dates::time(s)"]);
    assert_eq!(found("(other::time(s))", false), ["other::time(s)"]);
    for (code, formatter) in [
        ("other::time(s)", true),
        ("clock.time(s)", true),
        ("clock.time(s)", false),
        ("fn time(s: &str)", true),
        ("fn time(s: &str)", false),
        ("set_time(s)", true),
        ("set_time(s)", false),
    ] {
        assert_eq!(found(code, formatter), Vec::<&str>::new(), "{code}");
    }
}
