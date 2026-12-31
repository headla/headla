//! Which system tables keep a counter key, and which ones the docs give a reason for (issue #449).
//!
//! System rows are named by time-ordered UUIDs (#286). A `headla_*` table whose `id` comes from a counter (`serial`,
//! `bigserial`, `smallserial` or an identity column, made in `CREATE TABLE` or added by `ALTER TABLE`) is an exception, and
//! `docs/data-model.md` lists each one in its section [`SECTION`] with the reason; [`compare`] holds the two together.
//!
//! The SQL is read as tokens: keywords in any case, quoted names without their quotes, and comments (`--`, `/* */`), string
//! literals and dollar-quoted bodies skipped as a whole, so a `--` inside a string does not cut a line short.

use std::collections::BTreeSet;

/// The heading in `docs/data-model.md` whose table lists each system table that keeps a counter, with the reason.
pub const SECTION: &str = "Tables that keep a counter";

/// The column types that take their values from a counter.
const SERIALS: [&str; 6] = [
    "serial",
    "bigserial",
    "smallserial",
    "serial2",
    "serial4",
    "serial8",
];

/// What the migrations and the docs disagree on; both sets are empty when they agree.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Mismatch {
    /// Tables made with a counter key that the docs do not list.
    pub undocumented: BTreeSet<String>,
    /// Tables the docs list that no migration makes with a counter key.
    pub stale: BTreeSet<String>,
}

/// Compares the tables made with a counter key (from [`counter_tables`]) with the rows of the section [`SECTION`].
pub fn compare(made: &BTreeSet<String>, markdown: &str) -> Mismatch {
    let documented = documented_counters(markdown);
    Mismatch {
        undocumented: made.difference(&documented).cloned().collect(),
        stale: documented.difference(made).cloned().collect(),
    }
}

/// One piece of SQL text: a word (unquoted ones in lower case, quoted ones as written), one sign, or a skipped literal.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    Sym(char),
    Text,
}

fn is_word(t: Option<&Token>, word: &str) -> bool {
    matches!(t, Some(Token::Word(w)) if w == word)
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The index just after the first `end` at or after `from` (the end of the text when there is none).
fn skip_past(chars: &[char], from: usize, end: &[char]) -> usize {
    (from..chars.len())
        .find(|&j| chars[j..].starts_with(end))
        .map_or(chars.len(), |j| j + end.len())
}

/// The index just after the quote that closes the one at `start` (a doubled quote stays inside).
fn skip_quoted(chars: &[char], start: usize, quote: char) -> usize {
    let mut j = start + 1;
    while j < chars.len() {
        if chars[j] == quote {
            if chars.get(j + 1) == Some(&quote) {
                j += 2;
                continue;
            }
            return j + 1;
        }
        j += 1;
    }
    chars.len()
}

/// The tag of a dollar quote at `start` (`$$` or `$name$`, digits allowed after the first character), or `None` for a `$1`
/// parameter.
fn dollar_tag(chars: &[char], start: usize) -> Option<Vec<char>> {
    if chars.get(start + 1).is_some_and(char::is_ascii_digit) {
        return None;
    }
    let len = chars[start + 1..]
        .iter()
        .take_while(|c| word_char(**c))
        .count();
    (chars.get(start + 1 + len) == Some(&'$')).then(|| chars[start..start + len + 2].to_vec())
}

/// Reads one token at `i`, pushes it (comments and spaces push nothing) and returns the index after it.
fn token_at(chars: &[char], i: usize, out: &mut Vec<Token>) -> usize {
    let next = chars.get(i + 1).copied();
    match chars[i] {
        '-' if next == Some('-') => skip_past(chars, i, &['\n']),
        '/' if next == Some('*') => skip_past(chars, i + 2, &['*', '/']),
        '\'' => {
            out.push(Token::Text);
            skip_quoted(chars, i, '\'')
        }
        '"' => {
            let end = skip_quoted(chars, i, '"');
            let inner: String = chars[i + 1..end.saturating_sub(1).max(i + 1)]
                .iter()
                .collect();
            out.push(Token::Word(inner.replace("\"\"", "\"")));
            end
        }
        '$' => match dollar_tag(chars, i) {
            Some(tag) => {
                out.push(Token::Text);
                skip_past(chars, i + tag.len(), &tag)
            }
            None => {
                out.push(Token::Sym('$'));
                i + 1
            }
        },
        c if word_char(c) => {
            let len = chars[i..].iter().take_while(|c| word_char(**c)).count();
            let word: String = chars[i..i + len].iter().collect();
            out.push(Token::Word(word.to_lowercase()));
            i + len
        }
        c if c.is_whitespace() => i + 1,
        c => {
            out.push(Token::Sym(c));
            i + 1
        }
    }
}

fn tokens(sql: &str) -> Vec<Token> {
    let chars: Vec<char> = sql.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < chars.len() {
        i = token_at(&chars, i, &mut out);
    }
    out
}

/// After `<verb> [modifiers] TABLE [IF [NOT] EXISTS] [ONLY] [schema.]name`: the table name and the tokens after it.
fn table_after<'a>(t: &'a [Token], verb: &str) -> Option<(String, &'a [Token])> {
    if !is_word(t.first(), verb) {
        return None;
    }
    let modifiers = ["unlogged", "temp", "temporary"];
    let mut k = 1 + t[1..]
        .iter()
        .take_while(|w| modifiers.iter().any(|m| is_word(Some(w), m)))
        .count();
    if !is_word(t.get(k), "table") {
        return None;
    }
    k += 1;
    while ["if", "not", "exists", "only"]
        .iter()
        .any(|w| is_word(t.get(k), w))
    {
        k += 1;
    }
    let Some(Token::Word(mut name)) = t.get(k).cloned() else {
        return None;
    };
    while let (Some(Token::Sym('.')), Some(Token::Word(part))) = (t.get(k + 1), t.get(k + 2)) {
        name = part.clone();
        k += 2;
    }
    Some((name, &t[k + 1..]))
}

/// The clauses of `t` split at its commas outside parentheses, up to a closing `)` or an `end` sign outside them.
fn clauses(t: &[Token], end: char) -> Vec<&[Token]> {
    let (mut depth, mut start, mut all) = (0usize, 0, Vec::new());
    for (j, token) in t.iter().enumerate() {
        match token {
            Token::Sym('(') => depth += 1,
            Token::Sym(')') if depth == 0 => return finish(all, &t[start..j]),
            Token::Sym(')') => depth -= 1,
            Token::Sym(c) if depth == 0 && *c == end => return finish(all, &t[start..j]),
            Token::Sym(',') if depth == 0 => {
                all.push(&t[start..j]);
                start = j + 1;
            }
            _ => {}
        }
    }
    finish(all, &t[start..])
}

fn finish<'a>(mut all: Vec<&'a [Token]>, last: &'a [Token]) -> Vec<&'a [Token]> {
    all.push(last);
    all
}

/// The column definition after its name: a serial type, `GENERATED … AS IDENTITY` (also `ADD GENERATED` on an existing
/// column), or a default from a sequence (`nextval`).
fn is_counter_type(rest: &[Token]) -> bool {
    let serial = SERIALS.iter().any(|s| is_word(rest.first(), s));
    let has = |w: &str| rest.iter().any(|t| is_word(Some(t), w));
    serial || (has("generated") && has("identity")) || has("nextval")
}

fn is_counter_id(column: &[Token]) -> bool {
    is_word(column.first(), "id") && is_counter_type(&column[1..])
}

/// One clause of an `ALTER TABLE`: `ADD [COLUMN] [IF NOT EXISTS] id <counter>` or `ALTER [COLUMN] id ADD GENERATED … IDENTITY`.
fn alters_to_counter(clause: &[Token]) -> bool {
    let verb_is = |w: &str| is_word(clause.first(), w);
    if !verb_is("add") && !verb_is("alter") {
        return false;
    }
    let skip = clause[1..]
        .iter()
        .take_while(|t| {
            ["column", "if", "not", "exists"]
                .iter()
                .any(|w| is_word(Some(t), w))
        })
        .count();
    is_counter_id(&clause[1 + skip..])
}

/// The `headla_*` tables of the SQL whose `id` column takes its values from a counter.
pub fn counter_tables(sql: &str) -> BTreeSet<String> {
    let t = tokens(sql);
    let mut found = BTreeSet::new();
    for i in 0..t.len() {
        let counter = if let Some((name, rest)) = table_after(&t[i..], "create") {
            let columns = match rest.first() {
                Some(Token::Sym('(')) => clauses(&rest[1..], ')'),
                _ => Vec::new(),
            };
            columns.iter().any(|c| is_counter_id(c)).then_some(name)
        } else if let Some((name, rest)) = table_after(&t[i..], "alter") {
            clauses(rest, ';')
                .iter()
                .any(|c| alters_to_counter(c))
                .then_some(name)
        } else {
            None
        };
        if let Some(name) = counter.filter(|n| n.starts_with("headla_")) {
            found.insert(name);
        }
    }
    found
}

/// The tables listed in the section [`SECTION`] of the markdown (rows `` | `headla_x` | reason | ``), each with a reason that
/// is not empty. The section ends at the next heading.
pub fn documented_counters(markdown: &str) -> BTreeSet<String> {
    let mut inside = false;
    let mut found = BTreeSet::new();
    for line in markdown.lines() {
        if line.starts_with('#') {
            inside = line.trim_start_matches('#').trim() == SECTION;
            continue;
        }
        if !inside {
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if let [_, table, reason, ..] = cells.as_slice() {
            let name = table.trim_matches('`');
            if name.starts_with("headla_") && table.starts_with('`') && !reason.is_empty() {
                found.insert(name.to_string());
            }
        }
    }
    found
}
