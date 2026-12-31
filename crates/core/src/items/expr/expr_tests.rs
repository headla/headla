//! Tests of the expression engine through its one interface: `Expression::parse`, `check` and `eval`.
//! The cases of the CEL specification that the subset uses (arithmetic, comparison, logic, text, null, the ternary) are in
//! `follows_the_cel_specification`; no existing test covers expressions, so these stand alone.

use super::{Expression, Kind};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

fn item(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn run(src: &str, v: Value) -> Value {
    Expression::parse(src)
        .and_then(|e| e.eval(&item(v), 1_800_000_000, |_| Kind::Any))
        .unwrap_or_else(|e| json!(format!("ERR {e}")))
}

fn refused(src: &str) -> String {
    Expression::parse(src)
        .map(|_| "parsed".to_string())
        .unwrap_or_else(|e| e.to_string())
}

#[test]
fn a_plus_b_is_five() {
    assert_eq!(run("a + b", json!({"a": 1, "b": 4})), json!(5));
}

#[test]
fn follows_the_cel_specification() {
    let cases = [
        ("1 + 2 * 3", json!(7)),
        ("(1 + 2) * 3", json!(9)),
        ("7 / 2", json!(3.5)),
        ("-3 + 5", json!(2)),
        ("1 < 2 && 2 < 3", json!(true)),
        ("1 > 2 || false", json!(false)),
        ("!true", json!(false)),
        ("2 == 2.0", json!(true)),
        ("'a' + 'b'", json!("ab")),
        ("'abc' == \"abc\"", json!(true)),
        ("'abc'.startsWith('ab')", json!(true)),
        ("size('four')", json!(4)),
        ("true ? 'y' : 'n'", json!("y")),
        ("null == null", json!(true)),
        ("1.5 * 2", json!(3)),
        ("1e0 + 1", json!(2)),
    ];
    for (src, want) in cases {
        assert_eq!(run(src, json!({})), want, "{src}");
    }
}

#[test]
fn money_and_names() {
    assert_eq!(
        run("price * quantity", json!({"price": 2.5, "quantity": 4})),
        json!(10)
    );
    assert_eq!(
        run(
            "first_name + \" \" + last_name",
            json!({"first_name": "Ada", "last_name": "Lovelace"})
        ),
        json!("Ada Lovelace")
    );
    assert_eq!(
        run(
            "published_at != null",
            json!({"published_at": "2026-01-01"})
        ),
        json!(true)
    );
    assert_eq!(
        run("published_at != null", json!({"published_at": null})),
        json!(false)
    );
    assert_eq!(run("published_at != null", json!({})), json!(false));
}

#[test]
fn the_functions_of_the_issue() {
    let cases = [
        ("round(2.567, 2)", json!(2.57)),
        ("round(2.5)", json!(3)),
        ("min(3, 1, 2)", json!(1)),
        ("max(3, 1, 2)", json!(3)),
        ("sum(1, 2, 3.5)", json!(6.5)),
        ("sum()", json!(0)),
        ("if(1 < 2, 'yes', 'no')", json!("yes")),
        ("if(1 > 2, 'yes', 'no')", json!("no")),
        ("concat('a', 1, true, 'b')", json!("a1trueb")),
        ("concat('a', null, 'b')", json!("ab")),
        ("lower('AbC')", json!("abc")),
        ("upper('AbC')", json!("ABC")),
        ("now()", json!("2027-01-15T08:00:00+00:00")),
        ("days_between('2026-03-01', '2026-02-01')", json!(28)),
        ("days_between('2026-02-01', '2026-03-01')", json!(-28)),
        (
            "hours_between('2026-01-01T12:00:00+00:00', '2026-01-01T09:30:00+00:00')",
            json!(2),
        ),
        ("coalesce(null, null, 'x', 'y')", json!("x")),
        ("coalesce(null)", Value::Null),
    ];
    for (src, want) in cases {
        assert_eq!(run(src, json!({})), want, "{src}");
    }
}

#[test]
fn a_function_that_gets_the_wrong_kind_says_so_in_words() {
    let said = run("round('x')", json!({}));
    assert_eq!(said, json!("ERR The formula cannot be worked out: Error executing function 'round': round needs numbers; got text."));
}

#[test]
fn an_empty_field_makes_the_formula_empty() {
    assert_eq!(run("a + b", json!({"a": 1, "b": null})), Value::Null);
    assert_eq!(run("a + b", json!({"a": 1})), Value::Null);
    assert_eq!(run("coalesce(b, 0) + a", json!({"a": 1})), json!(1));
}

#[test]
fn a_type_error_with_all_fields_filled_is_an_error() {
    assert!(run("a + b", json!({"a": 1, "b": "x"}))
        .as_str()
        .is_some_and(|s| s.starts_with("ERR ")));
}

#[test]
fn bad_formulas_are_refused_when_read() {
    assert_eq!(refused("   "), "The formula is empty.");
    assert!(refused("1 +").starts_with("The formula cannot be read"));
    // Of a formula of 1000 characters the refusal repeats at most 64 (issue #1754); `fault_tests` holds the cut to its edges.
    let long = refused(&format!("{} b", "a".repeat(998)));
    assert!(long.ends_with(&format!("| …{} b\n| {}^", "a".repeat(61), ".".repeat(63))));
    assert!(refused(&"1+".repeat(600)).contains("longer than 1000"));
    let deep = format!("{}1{}", "(".repeat(40), ")".repeat(40));
    assert!(refused(&deep).contains("nests brackets"));
    // Chains of operators are limited too: they make a deep tree with no brackets at all.
    let bangs = format!("{}true", "!".repeat(990));
    assert!(refused(&bangs).contains("operators"));
    assert!(refused(&format!("1{}", "+1".repeat(200))).contains("operators"));
    assert!(refused(&format!("{}1", "- ".repeat(60))).contains("operators"));
    // Arguments and list items are limited: each one is a copy of its operand.
    let many = vec!["a"; 17].join(", ");
    assert!(refused(&format!("concat({many})")).contains("more than 16 items"));
    assert!(refused(&format!("[{many}]")).contains("more than 16 items"));
    assert_eq!(
        refused(&format!("concat({})", vec!["a"; 16].join(", "))),
        "parsed"
    );
    assert_eq!(
        refused("[1, 2].all(x, x > 0)"),
        "all() is not allowed: formulas have no loops."
    );
    assert!(refused("'open").contains("not closed"));
}

#[test]
fn words_inside_a_text_are_not_rewritten() {
    assert_eq!(run("'if(1) 2 all()'", json!({})), json!("if(1) 2 all()"));
}

#[test]
fn names_its_fields() {
    let e = Expression::parse("if(has_discount, price * quantity, 0) + tax")
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(e.fields(), ["has_discount", "price", "quantity", "tax"]);
    // A log line of an expression names them too.
    let log = format!("{e:?}");
    assert!(log.contains("has_discount") && log.contains("tax"), "{log}");
}

// Closest test: `bad_formulas_are_refused_when_read`, which reads the error as it is displayed; the services take the sentence itself.
#[test]
fn the_sentence_of_a_refusal_is_the_one_that_is_shown() {
    let error = Expression::parse("")
        .err()
        .map(|e| (e.message().to_string(), e.to_string()));
    let (message, shown) = error.unwrap_or_default();
    assert_eq!(message, shown);
    assert!(message.contains(' '), "a sentence: {message:?}");
}

#[test]
fn check_refuses_an_unknown_field_and_a_type_error() {
    let known: BTreeMap<String, Kind> = [
        ("a", Kind::Number),
        ("t", Kind::Text),
        ("d", Kind::Date),
        ("j", Kind::Any),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let check = |src: &str| {
        Expression::parse(src)
            .and_then(|e| e.check(&known))
            .map_err(|e| e.to_string())
    };
    assert_eq!(check("a * 2"), Ok(vec![Some(Kind::Number)]));
    assert_eq!(check("a > 1"), Ok(vec![Some(Kind::Bool)]));
    assert_eq!(check("concat(t, a)"), Ok(vec![Some(Kind::Text)]));
    assert_eq!(check("j + 1"), Ok(vec![None]));
    assert_eq!(
        check("days_between(now(), d)"),
        Ok(vec![Some(Kind::Number)])
    );
    assert_eq!(
        check("zz + 1"),
        Err("The formula reads \"zz\", which is not a field. The fields are: a, d, j, t.".into())
    );
    assert!(check("a + t").is_err());
    assert!(check("upper(a)").is_err());
}

#[test]
fn raw_and_triple_quoted_texts_cannot_hide_a_loop() {
    // The closest test is `follows_the_cel_specification`; a refusal needs its own sentence check.
    let raw = r#"r'\' + [1].all(x, x > 0) + "'\""#;
    assert!(refused(raw).contains("no loops"), "{}", refused(raw));
    let triple = r#"'''a'b''' + [1].exists(x, x > 0)"#;
    assert!(refused(triple).contains("no loops"), "{}", refused(triple));
    for prefix in ["br", "bR", "Br", "BR"] {
        let bytes = format!(r"{prefix}'\' + [1].all(x, x > 0) + b'\''");
        assert!(refused(&bytes).contains("no loops"), "{}", refused(&bytes));
        // The prefix `b` makes bytes, which are no result of a formula: `string()` reads them as text.
        let read = run(&format!(r"string({prefix}'a\\b')"), json!({}));
        assert_eq!(read, json!(r"a\\b"), "{prefix}");
    }
    let names = json!({"br": 1, "bracket": 2});
    assert_eq!(run("br + bracket", names), json!(3));
    assert_eq!(run(r"r'a\b' + 'c'", json!({})), json!("a\\bc"));
    assert_eq!(
        run("'''it's''' + \"\"\"a\"b\"\"\"", json!({})),
        json!("it'sa\"b")
    );
}

#[test]
fn a_comment_cannot_hide_a_loop() {
    // The closest test is `raw_and_triple_quoted_texts_cannot_hide_a_loop`: a comment is a different way to break the word from its dot.
    let looped = "[1, 2].//\nall(x, x > 0)";
    assert!(
        refused(looped).contains("has no comments"),
        "{}",
        refused(looped)
    );
    assert!(refused("1 // 2").contains("has no comments"));
    assert_eq!(run("'a // b'", json!({})), json!("a // b"));
}

#[test]
fn size_and_index_work_with_numbers_that_are_doubles() {
    let cases = [
        ("size(name) + 1", json!({"name": "four"}), json!(5)),
        ("size(tags) * 2", json!({"tags": [1, 2, 3]}), json!(6)),
        ("size('ab') > 1", json!({}), json!(true)),
        ("[1, 2][0] + 1", json!({}), json!(2)),
        ("tags[1] + 1", json!({"tags": [1, 2]}), json!(3)),
    ];
    for (src, data, want) in cases {
        assert_eq!(run(src, data), want, "{src}");
    }
}
