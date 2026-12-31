//! Which of two bindings of one name the test schema rule means (issue #1791). A file of its own: with these cases
//! `planted_tests.rs` would pass 300 lines.

use super::bound::{alone, arms, closures, last_pattern, opens_closure};
use super::origins::{parts, until};
use super::planted_tests::reported_beside_config;

/// The closest tests are those of `planted_tests.rs` on names, which are bound once, or twice in one block; here a second
/// binding of the same name stands in a block, a loop, a closure or an arm, and holds only there.
#[test]
fn a_binding_counts_only_where_its_block_still_stands() {
    let fixed = "let schema = \"it_x\";";
    let made = "let schema = made();";
    for inner in [
        "{\nLET\nother(&schema);\n}",
        "if ready {\nLET\n}",
        "if let Some(schema) = first() {\nother(schema);\n}",
        "while let Some(schema) = next() && ready {\nother(schema);\n}",
        "for schema in [made(), \"it_a\"] {\nother(schema);\n}",
        // No block follows the words of a text.
        "other(\"for schema in a list\");",
        "for Env { schema, .. } in all {\nother(schema);\n}",
        "let n = a | b(schema) | c;\nlet either = a || b(schema) || c;",
        "match all {\nSome(schema) => {\nother(schema);\n}\nNone => {}\n}",
        "fn inner() {\nLET\n}",
        "all.map(|schema| other(schema));",
        "all.map(move |(schema, n)| { other(schema) }, 1);",
        "match all {\nSome(schema) => other(schema),\nOther { schema } if ready => {\nother(schema);\n}\n_ => {}\n}",
    ] {
        // The binding inside is over, so the one before it is meant.
        let kept = format!("fn a() {{\n{fixed}\n{}\nconfig(schema);\n}}", inner.replace("LET", made));
        assert_eq!(reported_beside_config(&kept), ["config(schema);"], "{kept}");
        let free = format!("fn a() {{\n{made}\n{}\nconfig(schema);\n}}", inner.replace("LET", fixed));
        assert_eq!(reported_beside_config(&free), [""; 0], "{free}");
    }
    for inner in [
        "for (schema, n) in [(\"it_a\", 1)] {\nconfig(schema);\n}",
        "for schema in [\"it_a\"] {\nconfig(schema);\n}",
        "if let Some(schema) = first() {\nconfig(schema);\n}",
        "if ready && let Some(schema) = first() {\nconfig(schema);\n}",
        "let Some(schema) = first() else { return };\nconfig(schema);",
        "let (schema, n): (&str, u8) = pair();\nconfig(schema);",
        "all.map(|schema| {\nconfig(schema);\n});",
        "all.map(1, move |(schema, n): (&str, u8)| {\nconfig(schema);\n});",
        "let each = |n, schema| {\nconfig(schema);\n};",
        "let go = async |schema: &str| {\nconfig(schema);\n};",
        "all.each(&|schema| {\nconfig(schema);\n});",
        "all.map(|schema: &str| -> Result<(), u8> {\nconfig(schema);\n});",
        "all.map(|schema| read::<u8, u8>(\nconfig(schema);\n));",
        "match all {\nSome(schema) => read::<Vec<u8>, u8>(\nconfig(schema);\n),\nNone => {}\n}",
        "for Env { schema, .. } in all {\nconfig(schema);\n}",
        "if let Some(schema) = all.find(|n| n.new && n.ok) {\nconfig(schema);\n}",
        "if let Some(schema) = &first(\" && \") && let Env { id, .. } = env {\nconfig(schema);\n}",
        "if let Some(schema) = first() && ok(|| { let n = 1; n }) {\nconfig(schema);\n}",
        "if let Some(schema) = first()\n    && opens(\nconfig(schema);\n) {}",
        "match all {\nNone => {}\nSome(schema)\nif ready =>\n{\nconfig(schema);\n}\n}",
        "match all {\nNone => {}\nOther {\nschema,\n} => {\nconfig(schema);\n}\n}",
        "match all {\nSome(schema) if opens(\nconfig(schema);\n) => {}\n}",
        "match all {\nSome(schema) if ready => {\nconfig(schema);\n}\n}",
    ] {
        // The name inside is not the one made before, nor the parameter of the function.
        let body = format!("{made}\n{inner}");
        assert_eq!(
            reported_beside_config(&format!("fn a() {{\n{body}\n}}")),
            ["config(schema);"],
            "{body}"
        );
        let wrapper = format!("fn a(schema: &str) {{\n{inner}\n}}");
        assert_eq!(
            reported_beside_config(&wrapper),
            ["config(schema);"],
            "{wrapper}"
        );
    }
}

/// The closest test is the one above; it cannot tell a place that is read too widely from a right one when both are reported. This holds the
/// pieces of text themselves.
#[test]
fn a_pattern_is_read_from_its_first_to_its_last_character() {
    for (pattern, wanted) in [
        ("schema", true),
        (" mut schema ", true),
        ("schema: &str", true),
        ("other", false),
        ("schema::Own(n)", false),
        ("schema @ Some(_)", false),
        ("(schema, n)", false),
    ] {
        assert_eq!(alone(pattern, "schema"), wanted, "{pattern}");
    }
    for head in [
        "f(", "f(n, ", "= move ", "= async ", "return ", "=> ", "f(&", "f(&mut ",
    ] {
        assert!(opens_closure(head), "{head}");
    }
    for head in [
        "a ",
        "f(n) ",
        "a |",
        "n? ",
        "\"a\" ",
        "Env { .. } ",
        "all[1] ",
    ] {
        assert!(!opens_closure(head), "{head}");
    }
    let before = "match all {";
    for arm in [
        "\nSome(schema)",
        "\n(schema, [n, _])",
        "\nOther { schema }",
        "\nOne { schema } | Two { schema }",
        "\nOne { schema } if opens(schema)",
        "\nSome(schema) if n == \",\" || n == ')' || n.ends_with(\"{\")",
    ] {
        for head in [
            "",
            "\nNone => {}",
            "\nNone => { f(1); }",
            "\nNone => f(1, 2),",
        ] {
            let text = format!("{before}{head}{arm}");
            assert_eq!(last_pattern(&text), arm, "{text}");
        }
    }
    assert_eq!(last_pattern("schema"), "schema");
    // The end of a type (`>`) before the second bar opens no closure of its own.
    let text = "all.map(|schema: Vec<u8>| f(schema), 1); all.map(|n| n);";
    let seen = closures(text, "schema").into_iter().map(|b| &text[b.seen]);
    assert_eq!(seen.collect::<Vec<_>>(), [" f(schema)"]);
    let text = "match all {\nNone => f(1),\nSome(schema) if ready => f(schema),\n_ => {}\n}";
    let seen = arms(text, "schema").into_iter().map(|b| &text[b.seen]);
    assert_eq!(seen.collect::<Vec<_>>(), [" if ready => f(schema)"]);
}

/// The closest test is the one above, on patterns. A comma in the types of a call (`f::<A, B>(c)`) ends no value and parts no arguments.
#[test]
fn a_comma_in_the_types_of_a_call_ends_nothing() {
    for (piece, rest) in [
        ("a < b", ", c"),
        ("a > b", ", c"),
        ("f::<A, B>(c, d)", ", e"),
        ("f::<Vec<A>, fn(B, C) -> D>(c)", ", e"),
        ("f::<A>()", ") - g::<B>()"),
    ] {
        assert_eq!(until(&format!("{piece}{rest}"), ","), piece);
    }
    for (text, wanted) in [
        (
            "a, f::<A, B>(c, d), \"e, f\") + g(h, i)",
            vec!["a", " f::<A, B>(c, d)", " \"e, f\""],
        ),
        ("a,)", vec!["a", ""]),
        (")", vec![""]),
        ("a", vec!["a"]),
    ] {
        assert_eq!(parts(text), wanted, "{text}");
    }
    let wrapper = "fn open(url: &str, n: u8, schema: &str) {\nconfig(schema);\n}";
    let fixed = format!("{wrapper}\nfn a() {{\nopen(read::<A, B>(), made(), \"it_x\");\n}}");
    let found = ["open(read::<A, B>(), made(), \"it_x\");"];
    assert_eq!(reported_beside_config(&fixed), found);
    let free = format!("{wrapper}\nfn a() {{\nopen(\"it_x\", read::<A, B>(), made());\n}}");
    assert_eq!(reported_beside_config(&free), [""; 0]);
}
