//! The colour tokens of the two built-in themes (read from the token files of the admin stylesheet, the one place they are written)
//! and the check of a set of tokens against the contrast minimum of WCAG 2.2: every pair of `pairs.rs`, and the few pairs that are
//! not a token over a token.

use super::colour::{blend, parse_css, ratio, Rgb};
use super::pairs::{AAA, PAIRS};
use serde::Serialize;
use std::collections::BTreeMap;

/// The tokens of one theme: name (`--gray-6`) to value as written.
pub type Tokens = BTreeMap<String, String>;

const LIGHT: &str = include_str!("../../../../../admin/styles/tokens/light.css");
const DARK: &str = include_str!("../../../../../admin/styles/tokens/dark.css");

/// The stylesheet without its `/* … */` comments.
fn without_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        rest = rest[i..].find("*/").map_or("", |j| &rest[i + j + 2..]);
    }
    out + rest
}

/// The `--name: value;` pairs of a file of declarations.
fn declarations(css: &str) -> Tokens {
    without_comments(css)
        .split(';')
        .filter_map(|decl| {
            let (name, value) = decl.split_once(':')?;
            let name = name.trim();
            name.starts_with("--")
                .then(|| (name.to_string(), value.trim().to_string()))
        })
        .collect()
}

/// The tokens of the light theme, or of the dark one (the light tokens with the dark ones laid over them).
pub fn builtin(dark: bool) -> Tokens {
    let mut tokens = declarations(LIGHT);
    if dark {
        tokens.extend(declarations(DARK));
    }
    tokens
}

/// The colour of a token (or `#hex`, or `white`), laid over `under` when it is translucent; a token that names another
/// (`var(--gray-6)`) is that one. None when it is missing or not a colour.
pub fn colour(t: &Tokens, name: &str, under: Rgb) -> Option<Rgb> {
    let value = if name.starts_with("--") {
        t.get(name)?.as_str()
    } else {
        name
    };
    match value.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) {
        Some(other) => colour(t, other, under),
        None => parse_css(value).map(|c| blend(c, under)),
    }
}

/// A pair of colours that does not reach its minimum.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Failure {
    /// The token of the text or the control (or `white`).
    pub foreground: String,
    pub background: String,
    pub ratio: f64,
    pub needed: f64,
    /// What the pair is used for (`body text on a card`).
    pub what: String,
}

impl Failure {
    /// The failure as a sentence: what, the ratio it has and the ratio it needs.
    pub fn message(&self) -> String {
        format!(
            "{} is {:.2}:1 and needs {}:1.",
            self.what, self.ratio, self.needed
        )
    }
}

/// A pair that is not a token over a token: the tokens that make it, the colours, the smallest ratio and what it is.
type Extra = (
    (&'static str, &'static str),
    (Option<Rgb>, Option<Rgb>),
    f64,
    &'static str,
);

fn extras(t: &Tokens, surface: Rgb) -> Vec<Extra> {
    let on = |n: &str| colour(t, n, surface);
    let selected = on("--primary").map(|p| blend((p, 0.12), surface));
    let sign_in = ("--auth-bg", "--auth-bg");
    vec![
        (
            ("--primary-text", "--primary"),
            (on("--primary-text"), selected),
            4.5,
            "accent text on a selected row",
        ),
        (
            ("--gray-9", "--primary"),
            (on("--gray-9"), selected),
            4.5,
            "text on a selected row",
        ),
        (
            ("--auth-dim", sign_in.0),
            (on("--auth-dim"), on("--auth-bg")),
            4.5,
            "dimmed text on the sign-in page",
        ),
        (
            ("--auth-text", sign_in.0),
            (on("--auth-text"), on("--auth-bg")),
            7.0,
            "text on the sign-in page",
        ),
        (
            ("--auth-placeholder", "--auth-input-bg"),
            (on("--auth-placeholder"), on("--auth-input-bg")),
            4.5,
            "placeholder in a sign-in field",
        ),
        (
            ("--auth-border", sign_in.0),
            (on("--auth-border"), on("--auth-bg")),
            3.0,
            "border of a sign-in field",
        ),
    ]
}

/// Every pair of the theme that is below its minimum. `aaa` adds the 7:1 pairs of the built-in themes.
pub fn failures(t: &Tokens, aaa: bool) -> Vec<Failure> {
    let white = (255.0, 255.0, 255.0);
    let Some(surface) = colour(t, "--surface", white) else {
        return vec![];
    };
    let mut bad = vec![];
    let lists: Vec<_> = if aaa { vec![PAIRS, AAA] } else { vec![PAIRS] };
    for (fg, bg, min, what) in lists.into_iter().flatten() {
        // A translucent background (a tint) lies on the surface.
        let Some(back) = colour(t, bg, surface) else {
            continue;
        };
        let Some(text) = colour(t, fg, back) else {
            continue;
        };
        let got = ratio(text, back);
        if got < *min {
            bad.push(failure(fg, bg, (got, *min), what));
        }
    }
    for ((fg, bg), (text, back), min, what) in extras(t, surface) {
        let (Some(text), Some(back)) = (text, back) else {
            continue;
        };
        let got = ratio(text, back);
        if got < min {
            bad.push(failure(fg, bg, (got, min), what));
        }
    }
    bad
}

/// The tokens that the pairs of [`failures`] (the 7:1 ones included) and the surface name but the theme lacks or cannot read as
/// a colour, sorted, once each. [`failures`] skips such a pair, so a check of a built-in theme asserts this is empty.
pub fn unresolved(t: &Tokens) -> Vec<String> {
    let white = (255.0, 255.0, 255.0);
    let extra: Vec<&str> = extras(t, white)
        .into_iter()
        .flat_map(|((fg, bg), ..)| [fg, bg])
        .collect();
    let mut bad: Vec<String> = PAIRS
        .iter()
        .chain(AAA)
        .flat_map(|(fg, bg, _, _)| [*fg, *bg])
        .chain(extra)
        .chain(["--surface"])
        .filter(|n| colour(t, n, white).is_none())
        .map(str::to_string)
        .collect();
    bad.sort();
    bad.dedup();
    bad
}

fn failure(fg: &str, bg: &str, (got, min): (f64, f64), what: &str) -> Failure {
    Failure {
        foreground: fg.to_string(),
        background: bg.to_string(),
        ratio: (got * 100.0).round() / 100.0,
        needed: min,
        what: what.to_string(),
    }
}

#[cfg(test)]
#[path = "tokens_tests.rs"]
mod tests;
