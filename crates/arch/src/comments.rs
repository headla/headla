//! Source text without its comments, for the rules that read code (issue #426). A comment is dropped but its line
//! breaks are kept, so the lines still count as they did; an unclosed comment runs to the end of the text. Strings are
//! read as strings, so a `/*` or `//` inside one starts no comment.

/// The CSS of `css` without its comments (`/* ... */`, also across lines). A `/*` inside a quoted string or an
/// unquoted `url(...)` is text, not the start of a comment.
pub fn without_css_comments(css: &str) -> String {
    strip(css, css_token)
}

/// The Rust of `src` without its comments (`// ...`, also doc comments, and `/* ... */`, also nested). String,
/// raw string and character literals are kept as written.
pub fn without_rust_comments(src: &str) -> String {
    strip(src, rust_token)
}

/// The SQL of `sql` without its comments (`-- ...` and `/* ... */`, also nested). A `--` inside a quoted text or name is text; the body of
/// a function between `$$` is read as SQL.
pub fn without_sql_comments(sql: &str) -> String {
    strip(sql, sql_token)
}

/// The pieces of `sql` in order, without its comments: each quoted text or name is one piece as written, everything else comes character by
/// character.
pub fn sql_pieces(sql: &str) -> impl Iterator<Item = &str> {
    let kept = tokens(sql, sql_token).filter(|(_, comment)| !comment);
    kept.map(|(piece, _)| piece)
}

/// Every string literal of the Rust in `src`, raw ones too, as written with its quotes, and the line it starts on. A string inside a
/// comment is none.
pub fn rust_strings(src: &str) -> Vec<(usize, &str)> {
    let (mut found, mut line) = (vec![], 1);
    for (piece, comment) in tokens(src, rust_token) {
        if !comment && piece.contains('"') && !piece.starts_with('\'') {
            found.push((line, piece));
        }
        line += piece.matches('\n').count();
    }
    found
}

/// A piece of the text at the start of what is left: its length in bytes, and whether it is a comment.
type Token = (usize, bool);

/// The pieces of `text` in order, and whether each is a comment. `token` reads the next one from what is left and the character before it.
fn tokens(
    text: &str,
    token: fn(&str, Option<char>) -> Token,
) -> impl Iterator<Item = (&str, bool)> {
    let (mut rest, mut before) = (text, None);
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let (len, comment) = token(rest, before);
        // At least one character, so the reader never stands still.
        let (piece, after) = rest.split_at(len.max(one_char(rest)));
        (rest, before) = (after, piece.chars().next_back());
        Some((piece, comment))
    })
}

/// The text with each comment token replaced by its line breaks.
fn strip(text: &str, token: fn(&str, Option<char>) -> Token) -> String {
    let mut out = String::with_capacity(text.len());
    for (piece, comment) in tokens(text, token) {
        if comment {
            out.extend(piece.chars().filter(|c| *c == '\n'));
        } else {
            out.push_str(piece);
        }
    }
    out
}

/// The byte length of the first character of `rest` (1 for an empty `rest`, which the callers never pass).
fn one_char(rest: &str) -> usize {
    rest.chars().next().map_or(1, char::len_utf8)
}

/// The next CSS token: a comment, a quoted string, an unquoted `url(...)` or one character.
fn css_token(rest: &str, _before: Option<char>) -> Token {
    if let Some(after) = rest.strip_prefix("/*") {
        return (after.find("*/").map_or(rest.len(), |e| e + 4), true);
    }
    if rest.starts_with(['"', '\'']) {
        // A CSS string also ends at a line break.
        return (quoted(rest, true), false);
    }
    let url = rest
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case("url("));
    if url && !rest[4..].trim_start().starts_with(['"', '\'']) {
        return (rest.find(')').map_or(rest.len(), |e| e + 1), false);
    }
    (one_char(rest), false)
}

/// The next SQL token: a comment, a quoted text or name, or one character.
fn sql_token(rest: &str, before: Option<char>) -> Token {
    if rest.starts_with("--") {
        return (rest.find('\n').unwrap_or(rest.len()), true);
    }
    if rest.starts_with("/*") {
        return (nested_comment(rest), true);
    }
    let len = sql_quoted(rest, in_word(before));
    (len.unwrap_or_else(|| one_char(rest)), false)
}

/// The length of the SQL text or name that opens `rest`, if one does. A doubled quote stands for the quote itself; only a text that opens
/// with `E'` knows the backslash, and that `E` is a word of its own.
fn sql_quoted(rest: &str, in_word: bool) -> Option<usize> {
    let escapes = !in_word && (rest.starts_with("E'") || rest.starts_with("e'"));
    let mut chars = rest.char_indices().peekable();
    chars.next_if(|_| escapes);
    let (_, quote) = chars.next().filter(|(_, c)| matches!(c, '\'' | '"'))?;
    while let Some((at, c)) = chars.next() {
        if c == '\\' && escapes {
            chars.next();
        } else if c == quote && chars.next_if(|(_, next)| *next == quote).is_none() {
            return Some(at + 1);
        }
    }
    Some(rest.len())
}

/// Whether what follows `before` goes on with a word.
fn in_word(before: Option<char>) -> bool {
    before.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// The next Rust token: a comment, a string, a raw string, a character (or a lifetime) or one character.
fn rust_token(rest: &str, before: Option<char>) -> Token {
    if rest.starts_with("//") {
        return (rest.find('\n').unwrap_or(rest.len()), true);
    }
    if rest.starts_with("/*") {
        return (nested_comment(rest), true);
    }
    if let Some(len) = raw_string(rest).filter(|_| !in_word(before)) {
        return (len, false);
    }
    if rest.starts_with('"') {
        return (quoted(rest, false), false);
    }
    if rest.starts_with('\'') {
        return (character(rest), false);
    }
    (one_char(rest), false)
}

/// The length of the string that opens `rest` with its quote, up to and with the closing quote (a backslash escapes the
/// next character). With `ends_at_line`, a line break ends it too (left out).
fn quoted(rest: &str, ends_at_line: bool) -> usize {
    let quote = rest.chars().next().unwrap_or('"');
    let mut chars = rest.char_indices().skip(1);
    while let Some((at, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c == quote {
            return at + 1;
        } else if c == '\n' && ends_at_line {
            return at;
        }
    }
    rest.len()
}

/// The length of the Rust block comment that opens `rest`; block comments nest.
fn nested_comment(rest: &str) -> usize {
    let (mut depth, mut i) = (0usize, 0);
    while i < rest.len() {
        if rest[i..].starts_with("/*") {
            depth += 1;
            i += 2;
        } else if rest[i..].starts_with("*/") {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return i;
            }
        } else {
            i += one_char(&rest[i..]);
        }
    }
    rest.len()
}

/// The length of the raw string (`r"..."`, `r#"..."#`, also `br`) that opens `rest`, if one does.
fn raw_string(rest: &str) -> Option<usize> {
    let body = rest.strip_prefix("br").or_else(|| rest.strip_prefix('r'))?;
    let hashes = body.len() - body.trim_start_matches('#').len();
    let open = body[hashes..].strip_prefix('"')?;
    let close = format!("\"{}", "#".repeat(hashes));
    let start = rest.len() - open.len();
    Some(
        open.find(&close)
            .map_or(rest.len(), |e| start + e + close.len()),
    )
}

/// The length of the character literal (`'a'`, `'"'`, `'\''`, `'\u{1f600}'`) that opens `rest`, or 1 for the quote of
/// a lifetime (`'a`).
fn character(rest: &str) -> usize {
    let body = &rest[1..];
    if let Some(escaped) = body.strip_prefix('\\') {
        let skip = one_char(escaped);
        return escaped[skip..].find('\'').map_or(1, |e| 2 + skip + e + 1);
    }
    let len = one_char(body);
    if body[len.min(body.len())..].starts_with('\'') {
        2 + len
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    // The closest test is `planted_colours_outside_the_tokens_are_found` in `tests/styles.rs`, which checks the colour
    // rules over planted files; it cannot see the text that is left (the line count, the unclosed comment), so the
    // scanner has these tests of its own.
    use super::*;

    #[test]
    fn a_css_comment_keeps_its_line_breaks_and_an_unclosed_one_runs_to_the_end() {
        let css =
            ".a { top: 0; } /* one\ntwo\nthree */ .b { top: 1; }\n.c { top: 2; } /* open\n#fff\n";
        let out = without_css_comments(css);
        assert_eq!(
            out,
            ".a { top: 0; } \n\n .b { top: 1; }\n.c { top: 2; } \n\n"
        );
        assert_eq!(out.lines().count(), css.lines().count());
    }

    #[test]
    fn a_comment_start_inside_a_css_string_or_url_is_text() {
        for css in [
            ".s { content: \"/*\"; color: #f00; }",
            ".s { content: '/* \\' */'; color: #f00; }",
            ".u { background: url(a/*b.png); color: #f00; }",
        ] {
            assert_eq!(without_css_comments(css), css);
        }
        assert_eq!(
            without_css_comments(".q { content: \"a\nb /* x */\"; }"),
            ".q { content: \"a\nb \"; }"
        );
    }

    #[test]
    fn sql_comments_go_and_quoted_texts_and_names_stay() {
        let sql = "a -- one 'x\nb /* two /* nested */\n'y */ c /* open\n--";
        assert_eq!(without_sql_comments(sql), "a \nb \n c \n");
        for kept in [
            "'--' x",
            "'it''s --' x",
            "'\\' || 'é' || '/*'",
            "E'\\' --' x",
            "e'\\' --' x",
            "E'it''s \\' --' x",
            "\"a--b\" 'open --",
        ] {
            assert_eq!(without_sql_comments(kept), kept);
        }
        // Without the `E` a backslash is a character like any other, so the text ends at the next quote.
        assert_eq!(without_sql_comments("'\\' --' x"), "'\\' ");
        // Nor does a word that only ends in an `e` open such a text.
        assert_eq!(without_sql_comments("date'\\' --' x"), "date'\\' ");
    }

    #[test]
    fn rust_comments_of_every_form_go_and_literals_stay() {
        let src = "a(); /* x /* nested */ #250 */ b();// #250\n/// doc #246\nc(\"// #f00\", r#\"/* \"q\" */\"#);\n";
        assert_eq!(
            without_rust_comments(src),
            "a();  b();\n\nc(\"// #f00\", r#\"/* \"q\" */\"#);\n"
        );
        // The same literals alone, each with the line it starts on; a string in a comment and a character are none.
        let strings = "// \"no\"\nlet q = '\"';\nc(\"a\\\"\nb\", r#\"/* \"q\" */\"#);\nd(\"é\");\n";
        assert_eq!(
            rust_strings(strings),
            [(3, "\"a\\\"\nb\""), (4, "r#\"/* \"q\" */\"#"), (5, "\"é\"")]
        );
        let chars = "let q = '\"'; let e = '\\''; fn f<'a>(x: &'a str) {} // #fff\n";
        assert_eq!(
            without_rust_comments(chars),
            "let q = '\"'; let e = '\\''; fn f<'a>(x: &'a str) {} \n"
        );
        assert_eq!(without_rust_comments("x(); /* open\n#fff"), "x(); \n");
    }
}
