//! Reading a formula before it is parsed: the size limits, no loops, whole numbers written as doubles and the words the language
//! keeps for itself (`if`) allowed as function names. A call of `if` becomes a choice that works out one branch (`choice`).

use super::choice::Choices;
use super::ExprError;

/// The longest formula, in characters.
pub const MAX_SOURCE: usize = 1000;
/// The deepest nesting of brackets.
pub const MAX_DEPTH: usize = 24;
/// The most operators (`+`, `!`, `-`, `&&` and so on) in one formula: a long chain of them is a deep tree that the parser and the
/// evaluator walk one level at a time.
pub const MAX_OPERATORS: usize = 48;
/// The most arguments of one call, or items of one list: `concat(t, t, ...)` and `[t, t, ...]` copy their operands.
pub const MAX_ITEMS: usize = 16;
/// The largest text or list a formula may give, in bytes of its JSON.
pub const MAX_RESULT_BYTES: usize = 65_536;
/// Member calls that run a loop over a list (`list.all(x, ...)`).
const LOOPS: [&str; 6] = ["all", "exists", "exists_one", "map", "filter", "reduce"];
/// Words the language keeps, or whose own function answers a type that does not mix with doubles (`size`): a call of one is
/// written under another name for the parser, so the registry's function answers it.
const RESERVED: [&str; 4] = ["if", "for", "while", "size"];

/// The name the parser sees for the function `id`.
pub(super) fn callable(id: &str) -> String {
    if RESERVED.contains(&id) {
        format!("r_{id}")
    } else {
        id.to_string()
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// What the reader keeps while it walks the formula: the open brackets (true for an index) and the operators seen so far.
#[derive(Default)]
struct Scan {
    open: Vec<bool>,
    /// The commas seen in each open bracket, the outermost first.
    commas: Vec<usize>,
    operators: usize,
    choices: Choices,
}

impl Scan {
    /// Take one character that is not part of a text, a number or a name; refuse a formula that is too deep.
    fn operator(&mut self, c: char, call_or_index: bool) -> Result<(), ExprError> {
        if "([{".contains(c) {
            self.open.push(c == '[' && call_or_index);
            self.commas.push(0);
        } else if ")]}".contains(c) {
            self.open.pop();
            self.commas.pop();
        } else if c == ',' {
            if let Some(n) = self.commas.last_mut() {
                *n += 1;
            }
            if self.commas.last().is_some_and(|n| *n >= MAX_ITEMS) {
                return Err(ExprError::new(format!(
                    "A call or list in the formula has more than {MAX_ITEMS} items."
                )));
            }
        }
        self.operators += usize::from("+-*/%!<>=&|?:".contains(c));
        if self.operators > MAX_OPERATORS {
            return Err(ExprError::new(format!(
                "The formula has more than {MAX_OPERATORS} operators."
            )));
        }
        if self.open.len() > MAX_DEPTH {
            return Err(ExprError::new(format!(
                "The formula nests brackets more than {MAX_DEPTH} deep."
            )));
        }
        Ok(())
    }
}

/// The formula as the parser reads it, or why it is refused.
pub(super) fn rewrite(src: &str) -> Result<String, ExprError> {
    read(src, Choices::default())
}

/// The formula as [`rewrite`] gives it, but with the calls of `if` as they were written: for the sentence about one that does not parse.
pub(super) fn as_written(src: &str) -> Result<String, ExprError> {
    read(src, Choices::off())
}

fn read(src: &str, choices: Choices) -> Result<String, ExprError> {
    if src.trim().is_empty() {
        return Err(ExprError::new("The formula is empty."));
    }
    if src.chars().count() > MAX_SOURCE {
        return Err(ExprError::new(format!(
            "The formula is longer than {MAX_SOURCE} characters."
        )));
    }
    let chars: Vec<char> = src.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    let mut scan = Scan {
        commas: vec![0],
        choices,
        ..Scan::default()
    };
    while i < chars.len() {
        let c = chars[i];
        let prev = out.chars().rev().find(|p| !p.is_whitespace());
        let next = if let Some((quote, raw)) = text_at(&chars, i) {
            out.extend(&chars[i..quote]);
            copy_text(&chars, quote, raw, &mut out)?
        } else if c.is_ascii_digit() && !prev.is_some_and(|p| is_word(p) || p == '.') {
            let index = prev == Some('[') && scan.open.last() == Some(&true);
            copy_number(&chars, i, index, &mut out)
        } else if c.is_ascii_alphabetic() || c == '_' {
            copy_word(&chars, i, prev == Some('.'), &mut scan.choices, &mut out)?
        } else {
            if c == '/' && chars.get(i + 1) == Some(&'/') {
                return Err(ExprError::new("A formula has no comments: remove the //."));
            }
            scan.operator(c, prev.is_some_and(|p| is_word(p) || p == ']' || p == ')'))?;
            scan.choices.write(c, &mut out);
            i + 1
        };
        // Every branch reads at least one character. A reader that stood still would never end, on text a person sends.
        if next <= i {
            return Err(ExprError::new("The formula could not be read."));
        }
        i = next;
    }
    Ok(out)
}

/// Where the opening quote of a text that starts at `start` stands, and whether the text is raw (no escapes); None when no text
/// starts there. The language takes the prefixes `r`, `b` and `br`, each letter in either case; `rb` is a name.
fn text_at(chars: &[char], start: usize) -> Option<(usize, bool)> {
    let bytes = matches!(chars.get(start), Some('b' | 'B'));
    let after = start + usize::from(bytes);
    let raw = matches!(chars.get(after), Some('r' | 'R'));
    let quote = after + usize::from(raw);
    matches!(chars.get(quote), Some('\'' | '"')).then_some((quote, raw))
}

/// Copy a quoted text as the language reads it: `'...'`, `"..."`, triple-quoted (`'''...'''`) and raw (`r'...'` and `br'...'`,
/// no escapes), and return the index after it. Reading them the way the parser does keeps a loop from hiding in what looks like text.
fn copy_text(
    chars: &[char],
    start: usize,
    raw: bool,
    out: &mut String,
) -> Result<usize, ExprError> {
    let quote = chars[start];
    let triple = chars.get(start + 1) == Some(&quote) && chars.get(start + 2) == Some(&quote);
    let n = if triple { 3 } else { 1 };
    out.extend(std::iter::repeat_n(quote, n));
    let mut places = start + n..chars.len();
    while let Some(i) = places.next() {
        let closes = chars[i] == quote && (n == 1 || chars[i..].starts_with(&[quote; 3]));
        if closes {
            out.extend(std::iter::repeat_n(quote, n));
            return Ok(i + n);
        }
        out.push(chars[i]);
        // The letter after a backslash belongs to the escape, a quote too.
        if !raw && chars[i] == '\\' {
            out.extend(places.next().map(|escaped| chars[escaped]));
        }
    }
    Err(ExprError::new(
        "A text in the formula is not closed with a quote.",
    ))
}

/// Copy a number; a whole number gets `.0` so it is a double like every value of a field, except a list index (`list[0]`).
fn copy_number(chars: &[char], start: usize, index: bool, out: &mut String) -> usize {
    let digits = chars[start..].iter().take_while(|c| c.is_ascii_digit());
    let i = start + digits.count();
    out.extend(&chars[start..i]);
    let next = chars.get(i).copied();
    let fraction = next == Some('.') && chars.get(i + 1).is_some_and(char::is_ascii_digit);
    if !fraction && !index && !next.is_some_and(is_word) {
        out.push_str(".0");
    }
    i
}

/// Copy a name; refuse a loop, rename a call of a reserved word and note where a call of `if` starts.
fn copy_word(
    chars: &[char],
    start: usize,
    member: bool,
    choices: &mut Choices,
    out: &mut String,
) -> Result<usize, ExprError> {
    let letters = chars[start..].iter().take_while(|c| is_word(**c));
    let i = start + letters.count();
    let word: String = chars[start..i].iter().collect();
    let call = chars[i..].iter().find(|c| !c.is_whitespace()) == Some(&'(');
    if member && call && LOOPS.contains(&word.as_str()) {
        return Err(ExprError::new(format!(
            "{word}() is not allowed: formulas have no loops."
        )));
    }
    if !member && call && RESERVED.contains(&word.as_str()) {
        if word == "if" {
            choices.begins(out.len());
        }
        out.push_str(&callable(&word));
    } else {
        out.push_str(&word);
    }
    Ok(i)
}
