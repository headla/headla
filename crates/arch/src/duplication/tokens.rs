//! The tokens of a source file for the duplication rule: words, numbers, text literals and operators, each with the line it
//! starts on. Comments and white space are not tokens, so a copy that was only re-indented or re-commented is still a copy.
//! One reader serves Rust, CSS and the admin's scripts: `//` starts a comment in Rust and in a script, block comments nest only
//! in Rust, lifetimes, character literals and raw strings are read only in Rust, and template literals (`` `…` ``) and
//! regular expressions (`/…/`) only in a script, so a `//` or `/*` inside them is text, not a comment.

/// The language of a source file, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    /// A `.rs` file.
    Rust,
    /// A `.css` file.
    Css,
    /// A `.js` or `.mjs` file.
    Script,
}

impl Lang {
    /// The language of `path`: `.rs` is Rust, `.js` and `.mjs` a script, `.css` CSS; any other extension is refused.
    pub fn of(path: &str) -> Result<Self, String> {
        match path.rsplit_once('.').map(|(_, ext)| ext) {
            Some("rs") => Ok(Self::Rust),
            Some("js" | "mjs") => Ok(Self::Script),
            Some("css") => Ok(Self::Css),
            _ => Err(format!(
                "{path}: the duplication rule reads only .rs, .js, .mjs and .css files"
            )),
        }
    }

    /// Whether `//` starts a comment.
    fn line_comments(self) -> bool {
        self != Self::Css
    }
}

/// One token: its text and the line (from 1) it starts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The text of the token, as written.
    pub text: String,
    /// The line the token starts on, from 1.
    pub line: usize,
}

/// Operators of two characters that count as one token.
const PAIRS: [&str; 14] = [
    "::", "->", "=>", "==", "!=", "<=", ">=", "&&", "||", "..", "+=", "-=", "*=", "|=",
];

/// The tokens of `text`, read as `lang`.
pub fn tokens(text: &str, lang: Lang) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = vec![];
    let (mut at, mut line) = (0, 1);
    while at < chars.len() {
        let start_line = line;
        let end = token_end(&chars, at, lang);
        line += chars[at..end].iter().filter(|c| **c == '\n').count();
        let piece: String = chars[at..end].iter().collect();
        if !is_blank(&piece, lang) {
            out.push(Token {
                text: piece,
                line: start_line,
            });
        }
        at = end.max(at + 1);
    }
    out
}

/// White space or a comment: read, but not a token.
fn is_blank(piece: &str, lang: Lang) -> bool {
    piece.trim().is_empty()
        || piece.starts_with("/*")
        || (lang.line_comments() && piece.starts_with("//"))
}

/// Where the token (or blank, or comment) that starts at `at` ends.
fn token_end(c: &[char], at: usize, lang: Lang) -> usize {
    let next = c.get(at + 1).copied();
    let rust = lang == Lang::Rust;
    let script = lang == Lang::Script;
    match c[at] {
        ch if ch.is_whitespace() => run(c, at, char::is_whitespace),
        '/' if lang.line_comments() && next == Some('/') => run(c, at, |ch| ch != '\n'),
        '/' if next == Some('*') => block_comment_end(c, at, rust),
        '"' => quoted_end(c, at, '"'),
        '`' if script => quoted_end(c, at, '`'),
        '/' if script && regex_starts(c, at) => regex_end(c, at),
        '\'' if rust => quote_or_lifetime_end(c, at),
        '\'' => quoted_end(c, at, '\''),
        'r' | 'b' if rust && raw_start(c, at).is_some() => raw_end(c, at),
        ch if ch.is_alphanumeric() || ch == '_' => {
            run(c, at, |ch| ch.is_alphanumeric() || ch == '_')
        }
        _ => operator_end(c, at),
    }
}

/// The end of the run of characters from `at` that `keep` accepts.
fn run(c: &[char], at: usize, keep: impl Fn(char) -> bool) -> usize {
    let mut end = at;
    while end < c.len() && keep(c[end]) {
        end += 1;
    }
    end
}

/// The end of a `/* … */` comment; only Rust (`nests`) lets them nest.
fn block_comment_end(c: &[char], at: usize, nests: bool) -> usize {
    let (mut depth, mut end) = (0usize, at);
    while end < c.len() {
        if c[end] == '/' && c.get(end + 1) == Some(&'*') && (nests || depth == 0) {
            depth += 1;
            end += 2;
        } else if c[end] == '*' && c.get(end + 1) == Some(&'/') {
            depth -= 1;
            end += 2;
            if depth == 0 {
                return end;
            }
        } else {
            end += 1;
        }
    }
    end
}

/// The end of a literal between two `quote`s, with `\` escapes.
fn quoted_end(c: &[char], at: usize, quote: char) -> usize {
    let mut end = at + 1;
    while end < c.len() && c[end] != quote {
        end += if c[end] == '\\' { 2 } else { 1 };
    }
    (end + 1).min(c.len())
}

/// The keywords after which a `/` in a script starts a regular expression, as after an operator.
const REGEX_KEYWORDS: [&str; 12] = [
    "return",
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

/// A `/` that starts a regular expression in a script: one at the start, after an operator (but not after the `++` or `--`
/// that ends a name), an opening bracket, the `)` that closes the condition of `if`, `while` or `for`, or a keyword of
/// [`REGEX_KEYWORDS`] that is not read as a property (`obj.in`). After any other name, a number or a closing bracket it
/// divides.
fn regex_starts(c: &[char], at: usize) -> bool {
    let Some(last) = before(c, at) else {
        return true;
    };
    if word_char(c[last]) {
        let first = word_start(c, last);
        let word: String = c[first..=last].iter().collect();
        return REGEX_KEYWORDS.contains(&word.as_str()) && !is_property(c, first);
    }
    match c[last] {
        ')' => closes_condition(c, last),
        '+' | '-' if last > 0 && c[last - 1] == c[last] => false,
        ch => "(,=:[!&|?{};+-*%<>~^".contains(ch),
    }
}

/// A character of a name in a script.
fn word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}

/// The last character before `at` that is not white space.
fn before(c: &[char], at: usize) -> Option<usize> {
    c[..at].iter().rposition(|ch| !ch.is_whitespace())
}

/// The first character of the name that ends at `last`.
fn word_start(c: &[char], last: usize) -> usize {
    c[..last]
        .iter()
        .rposition(|ch| !word_char(*ch))
        .map_or(0, |i| i + 1)
}

/// Whether the name that starts at `first` follows a `.`, so it is a property, not a keyword.
fn is_property(c: &[char], first: usize) -> bool {
    before(c, first).is_some_and(|i| c[i] == '.')
}

/// Whether the `)` at `close` ends the condition of `if`, `while` or `for` (and not a call such as `a.if(x)`).
fn closes_condition(c: &[char], close: usize) -> bool {
    let mut depth = 0usize;
    for open in (0..=close).rev() {
        match c[open] {
            ')' => depth += 1,
            '(' if depth == 1 => {
                let Some(last) = before(c, open).filter(|i| word_char(c[*i])) else {
                    return false;
                };
                let first = word_start(c, last);
                let word: String = c[first..=last].iter().collect();
                return ["if", "while", "for"].contains(&word.as_str()) && !is_property(c, first);
            }
            '(' => depth -= 1,
            _ => {}
        }
    }
    false
}

/// The end of a regular expression: the `/` outside a `[…]` class, with `\` escapes, then its flags; a line break ends it,
/// also right after a `\`.
fn regex_end(c: &[char], at: usize) -> usize {
    let (mut end, mut class) = (at + 1, false);
    while end < c.len() && c[end] != '\n' {
        match c[end] {
            '\\' if c.get(end + 1) != Some(&'\n') => end += 1,
            '[' => class = true,
            ']' => class = false,
            '/' if !class => return run(c, end + 1, char::is_alphanumeric),
            _ => {}
        }
        end += 1;
    }
    end.min(c.len())
}

/// A Rust character literal (`'a'`, `'\n'`) or a lifetime (`'a`).
fn quote_or_lifetime_end(c: &[char], at: usize) -> usize {
    if c.get(at + 1) == Some(&'\\') || c.get(at + 2) == Some(&'\'') {
        return quoted_end(c, at, '\'');
    }
    run(c, at + 1, |ch| ch.is_alphanumeric() || ch == '_')
}

/// The number of `#` of a raw string that starts at `at` (`r"`, `r#"`, `br##"`), if one does.
fn raw_start(c: &[char], at: usize) -> Option<usize> {
    let r = if c[at] == 'b' { at + 1 } else { at };
    if c.get(r) != Some(&'r') || (at > 0 && (c[at - 1].is_alphanumeric() || c[at - 1] == '_')) {
        return None;
    }
    let hashes = run(c, r + 1, |ch| ch == '#') - (r + 1);
    (c.get(r + 1 + hashes) == Some(&'"')).then_some(hashes)
}

/// The end of a raw string: the `"` followed by as many `#` as it opened with.
fn raw_end(c: &[char], at: usize) -> usize {
    let hashes = raw_start(c, at).unwrap_or(0);
    let mut end = run(c, at, |ch| ch != '"') + 1;
    while end < c.len() {
        if c[end] == '"' && (1..=hashes).all(|k| c.get(end + k) == Some(&'#')) {
            return end + 1 + hashes;
        }
        end += 1;
    }
    end
}

/// One operator character, or a pair from [`PAIRS`].
fn operator_end(c: &[char], at: usize) -> usize {
    let pair: String = c[at..(at + 2).min(c.len())].iter().collect();
    if PAIRS.contains(&pair.as_str()) {
        at + 2
    } else {
        at + 1
    }
}

#[cfg(test)]
#[path = "tokens_tests.rs"]
mod tests;
