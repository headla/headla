//! Where a schema name in a test file comes from (issue #1791): the text itself, a binding before it in the same function, a parameter,
//! or a constant that every function of the file sees.

use super::bound::binding;
use super::{functions, offset, word, Func};
use crate::comments::rust_strings;
use crate::icon_buttons::scan::code_chars;

/// How far a name is followed from a constant to the next one (`const A: &str = B;`), which may stand anywhere, so two could name
/// each other. A `let` is followed only to one before it.
const HOPS: usize = 4;

/// What may open a bracket around names without making other ones of them.
const AROUND: [&str; 5] = ["[", "vec![", "(", "Some(", "String::from("];

/// Where the name of a schema comes from.
#[derive(Default)]
pub(super) enum Origin {
    /// A fixed text that makes a schema.
    Fixed,
    /// The parameter of this number: each call says what it is.
    Parameter(usize),
    /// A name that this rule cannot follow.
    Unknown,
    /// No fixed name: it is made when the test runs, or there is none.
    #[default]
    Made,
}

impl Origin {
    /// The origin of a list that holds a name of each of the two: what has to be reported wins.
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (told @ (Self::Fixed | Self::Unknown), _)
            | (_, told @ (Self::Fixed | Self::Unknown)) => told,
            (Self::Parameter(a), Self::Parameter(b)) if a != b => Self::Unknown,
            (Self::Parameter(n), _) | (_, Self::Parameter(n)) => Self::Parameter(n),
            (Self::Made, Self::Made) => Self::Made,
        }
    }
}

/// The start of `text` up to the first of `stops` or the bracket that closes around it; what stands in a string, a character literal
/// or a bracket of its own does not count, nor what stands in the types of a call (`f::<A, B>(c)`).
pub(super) fn until<'a>(text: &'a str, stops: &str) -> &'a str {
    let (mut depth, mut types) = (0usize, 0usize);
    for (i, c) in code_chars(text) {
        match c {
            '<' if types > 0 || text[..i].ends_with("::") => types += 1,
            // The end of an arrow closes no types.
            '>' if types > 0 && !text[..i].ends_with(['-', '=']) => types -= 1,
            _ if types > 0 => {}
            _ if depth == 0 && (stops.contains(c) || ")]}".contains(c)) => return &text[..i],
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    text
}

/// The parts of `text` between its commas, up to the bracket that closes around it. `scan::parts` also parts the types of a call.
pub(super) fn parts(text: &str) -> Vec<&str> {
    let mut rest = Some(text);
    let next = || {
        let part = until(rest?, ",");
        rest = rest?[part.len()..].strip_prefix(',');
        Some(part)
    };
    std::iter::from_fn(next).collect()
}

/// Does `text` hold a text that makes a schema: a literal of lower-case letters, digits and `_`?
fn has_fixed_name(text: &str) -> bool {
    rust_strings(text).iter().any(|(_, s)| {
        let s = s.trim_matches('"');
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    })
}

/// The values in the bracket that `text` opens with (`A` and `B` of `[A, B]`, `schema.into()` of `Some(schema.into())`); None when it
/// opens with none of `AROUND`.
fn elements(text: &str) -> Option<impl Iterator<Item = &str>> {
    let inner = AROUND.iter().find_map(|a| text.strip_prefix(a))?;
    let all = parts(inner).into_iter();
    Some(all.filter(|part| !part.trim().is_empty()))
}

/// The name that `text` passes on (`schema` of `schema.into()`, `NAME` of `common::NAME`), empty when the rule cannot read it; None
/// for a call, a macro, `None`, a number, a text and a field of `self`. With it: is a field of it read (`env.schema`)?
fn passed_on(text: &str) -> Option<(&str, bool)> {
    let mut rest = text;
    let mut name = word(rest);
    while let Some(next) = rest[name.len()..].strip_prefix("::") {
        if next.starts_with('<') {
            return None; // The types of a call: `made::<u8>()`.
        }
        rest = next;
        name = word(rest);
    }
    let literal = rest.starts_with(|c: char| c == '"' || c.is_ascii_digit());
    let tail = &rest[name.len()..];
    let field = tail.strip_prefix('.').is_some_and(|after| {
        let read = word(after);
        !after[read.len()..].starts_with('(')
    });
    let called = tail.starts_with(['(', '!']);
    (!literal && !called && !["None", "self"].contains(&name)).then_some((name, field))
}

/// The value of each `const` and `static` of the name `name` in `text`.
fn constants<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let found = ["const ", "static "].into_iter().flat_map(|keyword| {
        text.match_indices(keyword).filter_map(move |(i, _)| {
            let rest = &text[i + keyword.len()..];
            let value = rest[until(rest, "=;").len()..].strip_prefix('=')?;
            (word(rest) == name).then(|| until(value, ";"))
        })
    });
    found.collect()
}

/// A test file whose names are followed: its text and its functions.
#[derive(Default)]
pub(super) struct Names<'a> {
    text: &'a str,
    functions: Vec<Func>,
}

impl<'a> Names<'a> {
    pub fn of(text: &'a str) -> Self {
        let functions = functions(text);
        Self { text, functions }
    }

    /// The innermost function whose body holds the position `at`.
    pub fn function_at(&self, at: usize) -> Option<&Func> {
        let around = self.functions.iter().filter(|f| f.body.contains(&at));
        around.min_by_key(|f| f.body.len())
    }

    /// Where the schema name in `value`, a piece of the text, comes from.
    pub fn origin(&self, value: &'a str) -> Origin {
        self.follow(value, HOPS)
    }

    fn follow(&self, value: &'a str, hops: usize) -> Origin {
        if has_fixed_name(value) {
            return Origin::Fixed;
        }
        let value = value.trim_start_matches(|c: char| c.is_whitespace() || "&*".contains(c));
        if let Some(elements) = elements(value) {
            let origins = elements.map(|element| self.follow(element, hops));
            return origins.fold(Origin::Made, Origin::or);
        }
        let Some((name, field)) = passed_on(value) else {
            return Origin::Made;
        };
        if name.is_empty() {
            return Origin::Unknown;
        }
        match self.named(name, value, hops) {
            // The environment of a test holds the name that was made for it; where the environment comes from says nothing more.
            Origin::Parameter(_) | Origin::Unknown if field => Origin::Made,
            origin => origin,
        }
    }

    /// Where `name`, used in `value`, comes from.
    fn named(&self, name: &str, value: &'a str, hops: usize) -> Origin {
        if hops == 0 {
            return Origin::Unknown;
        }
        let at = offset(self.text, value);
        let own = self.function_at(at);
        if let Some(found) = own.and_then(|f| binding(self.text, name, &f.body, at)) {
            let next = found.value;
            return next.map_or(Origin::Unknown, |next| self.follow(next, hops));
        }
        if let Some(n) = own.and_then(|f| f.params.iter().position(|p| p == name)) {
            return Origin::Parameter(n);
        }
        let constant = self.constant(own, name);
        constant.map_or(Origin::Unknown, |next| self.follow(next, hops - 1))
    }

    /// The value of the constant or static `name` in `own`, else of the one outside of every function.
    fn constant(&self, own: Option<&Func>, name: &str) -> Option<&'a str> {
        let all = constants(self.text, name);
        let inside = |v: &&&str| own.is_some_and(|f| f.body.contains(&offset(self.text, v)));
        let outside = |v: &&&str| self.function_at(offset(self.text, v)).is_none();
        let found = all.iter().find(inside);
        found.or_else(|| all.iter().find(outside)).copied()
    }
}
