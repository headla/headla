//! Every value of the project inside a translated sentence of the admin is set apart from the words around it (issue #1324).

#[path = "isolated_values/plain.rs"]
mod plain;

use headla_arch::isolated_values::{bare_values, needless, Plain};
use headla_arch::source_scan::admin_sources;
use plain::PLAIN;

fn at(path: &str, code: &str) -> (String, String) {
    (path.to_string(), code.to_string())
}

/// Closest existing test: `dates_with_a_zone_are_drawn_through_the_shared_isolating_component` (`dates_isolated.rs`); it reads seven named
/// files for a date, so it cannot be extended to every `t!` call.
#[test]
fn every_value_of_the_project_in_a_sentence_is_set_apart() {
    let sources = admin_sources();
    let found = bare_values(&sources, &PLAIN);
    assert!(found.is_empty(), "pass these through `isolate`: {found:#?}");
    let old = needless(&sources, &PLAIN);
    assert!(old.is_empty(), "take these out of the list: {old:#?}");
    for p in PLAIN {
        assert!(!p.reason.is_empty(), "{} has no reason", p.key);
    }
}

/// Closest existing test: the one above; it reads the real tree, which holds no fault to find.
#[test]
fn a_bare_value_is_found_and_one_that_is_set_apart_is_not() {
    let bare = |code: &str| {
        let plain = [Plain {
            key: "a-hint",
            names: &["field"],
            reason: "a hint of a box",
        }];
        bare_values(&[at("admin/src/features/a.rs", code)], &plain)
            .into_iter()
            .map(|b| (b.key, b.name))
            .collect::<Vec<_>>()
    };
    let one = |key: &str, name: &str| vec![(key.to_string(), name.to_string())];
    assert_eq!(
        bare("t!(\"a-b\", n = isolate(f(1, 2)), field = x.title())"),
        one("a-b", "field")
    );
    assert_eq!(
        bare("t!(\n  \"a-b\",\n  role = role,\n  n = isolate(1)\n)"),
        one("a-b", "role")
    );
    assert!(bare("t!(\"a-b\", field = isolate(&x.title()), n = isolate(n))").is_empty());
    assert!(bare("let field = isolate(&x);\nt!(\"a-b\", field = field)").is_empty());
    assert!(bare("t!(\"a-hint\", field = x)").is_empty());
    assert!(bare("// t!(\"a-b\", field = x)\nt!(\"a-b\")").is_empty());
    assert!(bare("format!(\"a-b\", field = x)").is_empty());
    // A call after other code counts, a macro whose name only ends in `t` does not, and what stands in a call of its own is no argument.
    assert_eq!(bare("let s = t!(\"a-b\", field = x);"), one("a-b", "field"));
    assert!(bare("let s = my_t!(\"a-b\", field = x);").is_empty());
    assert!(bare("t!(\"a-b\", n = isolate(sum!(1, field = x)))").is_empty());
    assert!(
        bare("#[cfg(test)]\nmod tests {\n    fn f() { t!(\"a-b\", field = x); }\n}\n").is_empty()
    );
    // Issue #2001: a placeholder of any name is judged, and an entry of the list excuses the names it gives and no other one of its message.
    for name in ["n", "key", "f", "value", "who", "sent_to", "page", "MOST"] {
        assert_eq!(bare(&format!("t!(\"a-b\", {name} = x)")), one("a-b", name));
    }
    assert_eq!(bare("t!(\"a-hint\", field = x, n = y)"), one("a-hint", "n"));
    let elsewhere = [
        at("admin/src/i18n/a.rs", "t!(\"a-b\", field = x)"),
        at("crates/core/src/a.rs", "t!(\"a-b\", field = x)"),
    ];
    assert!(bare_values(&elsewhere, &[]).is_empty());
}

/// Closest existing test: the one above; it asks what the list lets through, this one which entries of the list let nothing through.
#[test]
fn an_entry_that_excuses_nothing_is_named() {
    let entry = |key, names| Plain {
        key,
        names,
        reason: "a number",
    };
    let sources = [at(
        "admin/src/features/a.rs",
        "t!(\"a-b\", n = 1, who = isolate(x)); t!(\"c-d\", total = 2)",
    )];
    let list = [
        entry("a-", &["n", "who"]),
        entry("", &["total", "count"]),
        entry("a-b", &["total"]),
        entry("gone", &["n"]),
    ];
    let want = ["a- who", " count", "a-b total", "gone n"];
    assert_eq!(needless(&sources, &list), want);
}
