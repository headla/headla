//! The tokens of the duplication rule, case by case: raw strings, lifetimes and character literals, regular expressions and
//! nested block comments. The closest tests are `white_space_and_comments_do_not_hide_a_copy` and
//! `a_copy_in_the_admin_scripts_is_found_with_their_line_comments_left_out` in `crates/arch/tests/duplication.rs`; they
//! cannot be extended because they see only whole copies through `find` (a token read wrong on both sides still matches),
//! and the reader is private to this module, so the exact tokens can be checked only here.

use super::{raw_start, tokens, Lang};

/// The texts of the tokens of `source`.
fn texts(source: &str, lang: Lang) -> Vec<String> {
    tokens(source, lang).into_iter().map(|t| t.text).collect()
}

/// Whether the script `code`, written with two `/`, reads both as division (two `/` tokens), not as a regular expression.
fn divides(code: &str) -> bool {
    texts(code, Lang::Script)
        .iter()
        .filter(|t| *t == "/")
        .count()
        == 2
}

/// A reader that never finishes holds the whole test run, so a fault that loops forever shows only as a run that timed
/// out. This test reads one source of each kind on its own thread and ends the run with a failure when the reading does
/// not finish in time. A new test: the closest is `block_comments_nest_only_in_rust`, but no test can stop itself once its
/// call loops, so only a watchdog beside the reader can turn the endless loop into a failure. Its name sorts first, so it
/// starts before the tests that would loop.
#[test]
fn a_bounded_time_is_enough_to_read_every_kind_of_token() {
    use std::sync::mpsc::{channel, RecvTimeoutError};
    let sources = [
        ("a /* x /* y */ z */ b", Lang::Rust),
        ("a /* x */ b", Lang::Css),
        ("x \"a\\\"b\" 'c' y", Lang::Rust),
        ("x 'ab' y", Lang::Css),
        ("x = /a\\/b/gi; t = `q`", Lang::Script),
        ("let b = r#\"q\"z\"#; word other", Lang::Rust),
    ];
    let (done, finished) = channel();
    std::thread::spawn(move || {
        for (source, lang) in sources {
            tokens(source, lang);
        }
        done.send(()).ok();
    });
    match finished.recv_timeout(std::time::Duration::from_secs(10)) {
        Ok(()) => {}
        Err(RecvTimeoutError::Disconnected) => panic!("the reader stopped with a panic"),
        Err(RecvTimeoutError::Timeout) => {
            eprintln!("the token reader did not finish in 10 s: it loops forever");
            std::process::exit(101);
        }
    }
}

#[test]
fn raw_strings_with_and_without_hashes_are_one_token_each() {
    let source = "let a = r\"x // y\"; let b = r#\"q\"z\"#; let c = br##\"a\"#b\"##;";
    let want = [
        "let",
        "a",
        "=",
        "r\"x // y\"",
        ";",
        "let",
        "b",
        "=",
        "r#\"q\"z\"#",
        ";",
        "let",
        "c",
        "=",
        "br##\"a\"#b\"##",
        ";",
    ];
    assert_eq!(texts(source, Lang::Rust), want);
}

#[test]
fn a_raw_string_at_the_start_of_a_file_or_without_its_end_is_one_token() {
    assert_eq!(texts("r\"a b\" x", Lang::Rust), ["r\"a b\"", "x"]);
    assert_eq!(texts("x = r\"abc", Lang::Rust), ["x", "=", "r\"abc"]);
}

#[test]
fn a_word_that_is_not_r_or_br_before_a_quote_is_a_word_and_a_string() {
    assert_eq!(texts("bx\"y\"", Lang::Rust), ["bx", "\"y\""]);
    assert_eq!(texts("(bar\"y\")", Lang::Rust), ["(", "bar", "\"y\"", ")"]);
}

#[test]
fn an_r_inside_or_at_the_end_of_an_identifier_does_not_start_a_raw_string() {
    let at = |source: &str, i: usize| raw_start(&source.chars().collect::<Vec<_>>(), i);
    assert_eq!(at("bar\"x\"", 2), None, "the r that ends `bar`");
    assert_eq!(at("_r\"x\"", 1), None, "the r after an underscore");
    assert_eq!(at("r\"x\"", 0), Some(0));
    assert_eq!(at("x r#\"y\"#", 2), Some(1));
    assert_eq!(at("x br##\"y\"##", 2), Some(2));
    assert_eq!(at("x b\"y\"", 2), None, "a byte string is not raw");
}

#[test]
fn lifetimes_and_character_literals_are_told_apart() {
    let source = "fn f<'a>(x: &'a u8) { let c = 'a'; let n = '\\n'; }";
    let want = [
        "fn", "f", "<", "'a", ">", "(", "x", ":", "&", "'a", "u8", ")", "{", "let", "c", "=",
        "'a'", ";", "let", "n", "=", "'\\n'", ";", "}",
    ];
    assert_eq!(texts(source, Lang::Rust), want);
}

#[test]
fn a_regular_expression_ends_at_its_slash_and_keeps_its_flags() {
    let source = "x = /a\\/b/gi + y;";
    assert_eq!(
        texts(source, Lang::Script),
        ["x", "=", "/a\\/b/gi", "+", "y", ";"]
    );
}

#[test]
fn a_slash_inside_a_class_does_not_end_a_regular_expression() {
    let source = "s = /[/]x/i; t";
    assert_eq!(texts(source, Lang::Script), ["s", "=", "/[/]x/i", ";", "t"]);
}

#[test]
fn a_regular_expression_without_its_end_stops_at_the_line_break() {
    assert_eq!(texts("(/ab\nc", Lang::Script), ["(", "/ab", "c"]);
    assert_eq!(
        texts("(/ab", Lang::Script),
        ["(", "/ab"],
        "the end of the file ends it too"
    );
}

// The next three tests are named by issue #613. The closest are `a_regular_expression_ends_at_its_slash_and_keeps_its_flags`
// and `a_regular_expression_without_its_end_stops_at_the_line_break`; they stay as they are because each checks one rule
// of the reader by its exact tokens, and the issue asks for each new rule under its own name.

#[test]
fn a_slash_after_return_starts_a_regular_expression() {
    let got = texts("return /a\\/\\/b/.test(x); y", Lang::Script);
    assert!(got.contains(&"/a\\/\\/b/".to_owned()), "{got:?}");
    assert_eq!(got.last().map(String::as_str), Some("y"), "{got:?}");
    // A keyword after other code: the word starts right after the last character that is not part of a name.
    for prefix in ["f(); ", "f();", "x=", "{ "] {
        let got = texts(&format!("{prefix}return /a\\/b/; y"), Lang::Script);
        assert_eq!(
            got[got.len() - 4..],
            ["return", "/a\\/b/", ";", "y"],
            "after `{prefix}`"
        );
    }
}

#[test]
fn a_slash_after_each_keyword_starts_a_regular_expression() {
    let keywords = [
        "typeof",
        "case",
        "in",
        "of",
        "delete",
        "void",
        "throw",
        "new",
        "instanceof",
        "yield",
        "await",
    ];
    for keyword in keywords {
        let got = texts(&format!("{keyword} /a\\/\\/b/.test(x); y"), Lang::Script);
        assert_eq!(got[..2], [keyword, "/a\\/\\/b/"], "after `{keyword}`");
        assert_eq!(
            got.last().map(String::as_str),
            Some("y"),
            "after `{keyword}`"
        );
    }
    assert_eq!(
        texts("areturn / 2 / x", Lang::Script),
        ["areturn", "/", "2", "/", "x"],
        "a name that only ends like a keyword divides"
    );
    // A keyword read as a property (`obj.in`, `a?.of`) is a name too: the `/` after it divides.
    for name in [
        "x_in", "x$in", "x2in", "obj.in", "x.return", "a?.of", "b . new",
    ] {
        assert!(divides(&format!("{name} / 2 / y")), "{name}");
    }
}

// The next two tests are named by issue #731. The closest is `a_slash_after_each_keyword_starts_a_regular_expression`; it
// stays as it is because it lists what comes before the `/` as words, and these cases are operators and brackets.

#[test]
fn a_slash_after_an_operator_starts_a_regular_expression() {
    for op in ["+", "-", "*", "%", "<", ">", "~", "^", "=>"] {
        let got = texts(&format!("x {op} /a\\/\\/b/.test(y); z"), Lang::Script);
        assert_eq!(got[1..3], [op, "/a\\/\\/b/"], "after `{op}`: {got:?}");
        assert_eq!(got.last().map(String::as_str), Some("z"), "after `{op}`");
    }
    // `++` and `--` before a `/` end a name (`x++`), so the `/` divides.
    assert!(divides("x++ / 2 / y") && divides("x-- / 2 / y"));
    // A lone `+` or `-` as the first character has nothing before it to double, and still starts a regular expression.
    for op in ["+", "-"] {
        assert_eq!(texts(&format!("{op}/a/"), Lang::Script), [op, "/a/"]);
    }
}

#[test]
fn a_slash_after_the_condition_of_if_while_or_for_starts_a_regular_expression() {
    for keyword in ["if", "while", "for"] {
        let got = texts(
            &format!("{keyword} (f(x)) /a\\/\\/b/.test(y); z"),
            Lang::Script,
        );
        assert!(got.contains(&"/a\\/\\/b/".to_owned()), "{keyword}: {got:?}");
        assert_eq!(got.last().map(String::as_str), Some("z"), "{keyword}");
    }
    // After the brackets of a call, or a name that only ends like a keyword, the `/` divides.
    for code in ["f(x) / 2 / y", "elif (x) / 2 / y", "a.if(x) / 2 / y"] {
        assert!(divides(code), "{code}");
    }
}

#[test]
fn a_regular_expression_ending_in_a_backslash_stops_at_the_line_break() {
    let got = texts("x = /a\\\nnext line", Lang::Script);
    assert_eq!(got, ["x", "=", "/a\\", "next", "line"]);
}

#[test]
fn block_comments_nest_only_in_rust() {
    assert_eq!(texts("a /* x /* y */ z */ b", Lang::Rust), ["a", "b"]);
    assert_eq!(texts("a /* x /* y */ b", Lang::Css), ["a", "b"]);
    assert_eq!(texts("a /* x /* y */ b", Lang::Script), ["a", "b"]);
    assert_eq!(
        texts("/* x */ a", Lang::Rust),
        ["a"],
        "a comment that opens the file"
    );
}

#[test]
fn a_comment_or_a_literal_without_its_end_runs_to_the_end_of_the_file() {
    assert_eq!(texts("a /* x", Lang::Rust), ["a"]);
    assert_eq!(texts("x \"ab", Lang::Rust), ["x", "\"ab"]);
}

#[test]
fn a_double_slash_is_two_operators_in_css() {
    assert_eq!(texts("a // b", Lang::Css), ["a", "/", "/", "b"]);
    assert_eq!(texts("a // b", Lang::Script), ["a"]);
}

#[test]
fn backticks_are_text_only_in_a_script() {
    assert_eq!(texts("a `b c` d", Lang::Script), ["a", "`b c`", "d"]);
    assert_eq!(
        texts("a `b c` d", Lang::Rust),
        ["a", "`", "b", "c", "`", "d"]
    );
}

#[test]
fn a_single_quote_starts_a_lifetime_only_in_rust() {
    assert_eq!(texts("x = 'ab';", Lang::Script), ["x", "=", "'ab'", ";"]);
    assert_eq!(texts("x = 'ab';", Lang::Css), ["x", "=", "'ab'", ";"]);
}

#[test]
fn a_slash_divides_outside_a_script_and_after_a_name() {
    assert_eq!(
        texts("x = /a/ b", Lang::Rust),
        ["x", "=", "/", "a", "/", "b"]
    );
    assert_eq!(texts("a / b / c", Lang::Script), ["a", "/", "b", "/", "c"]);
}

/// A new test, named in issue #614: no test reads [`Lang::of`] on its own; the closest, `backticks_are_text_only_in_a_script`,
/// passes the language by hand, so it never sees the extension.
#[test]
fn an_mjs_file_is_read_as_a_script() {
    assert_eq!(Lang::of("a.mjs"), Ok(Lang::Script));
    assert_eq!(Lang::of("a.js"), Ok(Lang::Script));
    assert_eq!(Lang::of("a.rs"), Ok(Lang::Rust));
    assert_eq!(Lang::of("a.css"), Ok(Lang::Css));
    // Issue #731: an unknown extension is refused, not read as CSS.
    for path in ["a.txt", "a", "a.rs.bak", "a.ts"] {
        assert!(Lang::of(path).is_err(), "{path}");
    }
}
