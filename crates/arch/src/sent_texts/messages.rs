//! The messages of a Rust source for the rule of [`super`]: every `format!`, the function it stands in, whether a constructor of a
//! refusal takes it, and the values its text names, each with whether it stands in quotes.

use crate::duplication::{tokens, Lang, Token};
use std::ops::Range;

/// The types whose constructors take what a refusal says.
const REFUSALS: [&str; 2] = ["ApiError", "FieldError"];

/// One `format!`.
pub(super) struct Message {
    /// The line it starts on.
    pub line: usize,
    /// The innermost function it stands in, or `-`.
    pub function: String,
    /// Is it an argument of a constructor of a refusal that is sent? What `ApiError::internal` takes goes to the log only.
    in_refusal: bool,
    /// What its text says, without its escapes.
    text: String,
    /// Its other arguments, each as its tokens without spaces.
    args: Vec<String>,
}

/// Every message of the Rust in `source`.
pub(super) fn messages(source: &str) -> Vec<Message> {
    let tokens = tokens(source, Lang::Rust);
    let (functions, refusals) = (functions(&tokens), refusals(&tokens));
    let starts = (0..tokens.len()).filter(|at| is(&tokens, *at, &["format", "!", "("]));
    starts
        .map(|at| {
            let mut args = arguments(&tokens, at + 2).into_iter();
            let around = functions.iter().filter(|(_, body)| body.contains(&at));
            let function = around.min_by_key(|(_, body)| body.len());
            Message {
                line: tokens[at].line,
                function: function.map_or("-", |(name, _)| *name).to_string(),
                in_refusal: refusals.iter().any(|r| r.contains(&at)),
                text: said(&args.next().unwrap_or_default()),
                args: args.collect(),
            }
        })
        .collect()
}

/// Are the tokens from `at` the `words`?
fn is(tokens: &[Token], at: usize, words: &[&str]) -> bool {
    let from = tokens.iter().skip(at).map(|t| t.text.as_str());
    from.take(words.len()).eq(words.iter().copied())
}

/// The tokens between the bracket at `open` and the one that closes it.
fn inside(tokens: &[Token], open: usize) -> Range<usize> {
    let (from, mut depth) = (open + 1, 0usize);
    let closes = |token: &Token| {
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" if depth == 0 => return true,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
        false
    };
    let within = tokens.iter().skip(from);
    from..within
        .clone()
        .position(closes)
        .map_or(tokens.len(), |n| from + n)
}

/// The block that starts at the first `{` from `at` on that stands in no `(` or `[`: the body of the function that starts there.
/// One that ends at a `;` before it (a method of a trait) has none.
fn body(tokens: &[Token], at: usize) -> Option<Range<usize>> {
    let mut depth = 0isize;
    let ends = |token: &Token| {
        match token.text.as_str() {
            "(" | "[" => depth += 1,
            ")" | "]" => depth -= 1,
            "{" | ";" => return depth <= 0,
            _ => {}
        }
        false
    };
    let open = at + tokens.iter().skip(at).position(ends)?;
    (tokens[open].text == "{").then(|| inside(tokens, open))
}

/// The functions that have a body, with their names.
fn functions(tokens: &[Token]) -> Vec<(&str, Range<usize>)> {
    let named = |at: usize| {
        let name = tokens.get(at + 1).map(|t| t.text.as_str())?;
        // `fn(u8)` is a type.
        let body = (name != "(").then(|| body(tokens, at))?;
        Some((name, body?))
    };
    let starts = (0..tokens.len()).filter(|at| tokens[*at].text == "fn");
    starts.filter_map(named).collect()
}

/// The arguments of every constructor of a refusal that is sent.
fn refusals(tokens: &[Token]) -> Vec<Range<usize>> {
    let constructor = |at: &usize| {
        let of_type = REFUSALS.iter().any(|name| is(tokens, *at, &[name, "::"]));
        let logged = tokens.get(at + 2);
        of_type
            && is(tokens, at + 3, &["("])
            && !logged.is_some_and(|t| t.text.eq_ignore_ascii_case("internal"))
    };
    let starts = (0..tokens.len()).filter(constructor);
    starts.map(|at| inside(tokens, at + 3)).collect()
}

/// The arguments of the call whose `(` stands at `open`, split at the commas that stand in no inner bracket.
fn arguments(tokens: &[Token], open: usize) -> Vec<String> {
    let (mut depth, mut args) = (0usize, vec![String::new()]);
    for token in &tokens[inside(tokens, open)] {
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
        match args.last_mut() {
            Some(last) if depth > 0 || token.text != "," => last.push_str(&token.text),
            _ => args.push(String::new()),
        }
    }
    args
}

/// What the text `literal` says: a raw one is read as it stands, in another one each escaped character is itself, and `\n`, `\r`,
/// `\t` and `\0` are a space, because they are no part of a word. `\u{201c}` is left out, because its braces hold no value.
fn said(literal: &str) -> String {
    let between = |text: &str| {
        let text = text.strip_prefix('"').unwrap_or(text);
        text.strip_suffix('"').unwrap_or(text).to_string()
    };
    if let Some(raw) = literal.strip_prefix('r') {
        return between(raw.trim_matches('#'));
    }
    let text = between(literal);
    let (mut said, mut rest) = (String::new(), text.chars());
    while let Some(c) = rest.next() {
        match c {
            '\\' => match rest.next() {
                Some('u') => drop(rest.find(|c| *c == '}')),
                Some('n' | 'r' | 't' | '0') => said.push(' '),
                escaped => said.extend(escaped),
            },
            _ => said.push(c),
        }
    }
    said
}

/// The placeholders of the text of a message: what stands in the braces, and whether it is quoted, by `"`, `` ` ``, `'` or `:?`. An
/// apostrophe (`can't`, `{name}'s`) is no quote.
fn placeholders(text: &str) -> Vec<(String, bool)> {
    let (mut found, mut quote, mut before) = (vec![], None, ' ');
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        let in_word = |c: char| c.is_alphanumeric() || c == '}';
        match c {
            '{' if rest.next_if_eq(&'{').is_none() => {
                let inner: String = rest.by_ref().take_while(|c| *c != '}').collect();
                let quoted = quote.is_some() || inner.ends_with('?');
                found.push((inner, quoted));
                before = '}';
                continue;
            }
            '"' | '`' if quote == Some(c) => quote = None,
            '\'' if quote == Some(c) && !rest.peek().is_some_and(|c| in_word(*c)) => quote = None,
            '"' | '`' if quote.is_none() => quote = Some(c),
            '\'' if quote.is_none() && !in_word(before) => quote = Some(c),
            _ => {}
        }
        before = c;
    }
    found
}

impl Message {
    /// The values the message repeats as they are given: those in quotes, and in a refusal the others too. Each is told as its argument
    /// says it (`c.collection`), or as the text names it (`{name}`).
    pub fn repeated(&self) -> Vec<String> {
        let named = |name: &str| {
            let mut given = self.args.iter().filter_map(|a| a.split_once('='));
            given.find(|(n, _)| *n == name).map(|(_, v)| v)
        };
        let (mut next, mut values) = (0, vec![]);
        for (inner, quoted) in placeholders(&self.text) {
            let name = inner.split(':').next().unwrap_or_default();
            let place = match name {
                "" => Some(next),
                _ => name.parse().ok(),
            };
            next += usize::from(name.is_empty());
            let value = match place {
                Some(n) => self.args.get(n).map(String::as_str),
                None => named(name).or(Some(name)),
            };
            values.extend(
                value
                    .filter(|_| quoted || self.in_refusal)
                    .map(String::from),
            );
        }
        values
    }
}
