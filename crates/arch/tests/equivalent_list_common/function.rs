//! Where the function a line of the equivalent list names sits in its file (issue #959): cargo-mutants names a
//! function by its last path part and the `impl` or module around it (`f`, `A::f`, `<impl X for A>::f`,
//! `tests::f`), so only a `fn` inside that very `impl` or module is taken, never a namesake elsewhere. The source
//! is formatted by rustfmt, so the block around a `fn` opens on the nearest line above it with less indentation
//! that does not go on inside a string literal or block comment (`literal.rs`).

use super::literal::continued_lines;

/// The 1-based lines of every `fn` the change `what` names in the file text `text`.
pub fn function_lines(text: &str, what: &str) -> Vec<usize> {
    let Some(path) = named_path(what) else {
        return Vec::new();
    };
    let (owner, name) = match path.rsplit_once("::") {
        Some((owner, name)) => (Some(named_owner(owner.trim())), name.trim()),
        None => (None, path.trim()),
    };
    let starts = [format!("fn {name}("), format!("fn {name}<")];
    let lines: Vec<&str> = text.lines().collect();
    let continued = continued_lines(&lines);
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| starts.iter().any(|s| l.contains(s.as_str())))
        .filter(|(n, _)| owner_of(&lines, &continued, *n) == owner)
        .map(|(n, _)| n + 1)
        .collect()
}

/// The function path a change names: after its last ` in ` (`replace + with - in A::f`), else between `replace `
/// and ` -> ` or ` with ` (`replace A::f -> u8 with 0`).
fn named_path(what: &str) -> Option<&str> {
    if let Some((_, path)) = what.rsplit_once(" in ") {
        return Some(path);
    }
    let rest = what.strip_prefix("replace ")?;
    let end = [" -> ", " with "]
        .iter()
        .filter_map(|s| rest.find(s))
        .min()?;
    rest.get(..end)
}

/// The block a function sits in: (the trait of an `impl` of one, the type, module or trait name).
type Owner = (Option<String>, String);

/// The owner as cargo-mutants writes it: `<impl X for a::A<T>>` gives (X, A); `a::A` gives (none, A).
fn named_owner(owner: &str) -> Owner {
    match owner
        .strip_prefix("<impl ")
        .and_then(|o| o.strip_suffix('>'))
    {
        Some(inner) => impl_owner(inner),
        None => (None, last_name(owner)),
    }
}

/// (trait, type) of an `impl` header after `impl` and its generics: `X for A<T>` or `A<T>`.
fn impl_owner(header: &str) -> Owner {
    match header.split_once(" for ") {
        Some((trait_name, type_name)) => (Some(last_name(trait_name)), last_name(type_name)),
        None => (None, last_name(header)),
    }
}

/// The last path part of a type or module, without generics, references or what follows a space.
fn last_name(path: &str) -> String {
    let path = path.trim().trim_start_matches('&');
    let end = path.find(['<', ' ', '{', '(']).unwrap_or(path.len());
    let path = path.get(..end).unwrap_or(path);
    path.rsplit("::").next().unwrap_or(path).to_string()
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The owner of the `fn` on the 0-based line `at`: the header of the nearest line above it with less indentation
/// (a lone `{` or `where` of a header over several lines, and a line that goes on inside a string literal or
/// block comment, as `continued` marks it, skipped); none at the top level of the file. A block that is no
/// `impl`, `mod` or `trait` owns it under a name no path can give (`{`).
fn owner_of(lines: &[&str], continued: &[bool], at: usize) -> Option<Owner> {
    let own = indent(lines.get(at)?);
    let above = lines.get(..at)?.iter().enumerate().rev();
    let (_, header) = above
        .filter(|(n, _)| !continued.get(*n).copied().unwrap_or(false))
        .filter(|(_, l)| !l.trim().is_empty() && indent(l) < own)
        .find(|(_, l)| !["{", "where"].contains(&l.trim()))?;
    Some(header_owner(header.trim()).unwrap_or((None, "{".to_string())))
}

/// The owner a block header opens (`impl<T> X for A<T> {`, `pub(crate) mod tests {`, `trait T {`).
fn header_owner(header: &str) -> Option<Owner> {
    let header = strip_visibility(header);
    let header = header.strip_prefix("unsafe ").unwrap_or(header);
    if let Some(rest) = header.strip_prefix("impl") {
        let rest = skip_generics(rest.trim_start());
        return Some(impl_owner(rest.trim_end_matches('{').trim()));
    }
    let named = ["mod ", "trait "]
        .iter()
        .find_map(|k| header.strip_prefix(k))?;
    Some((None, last_name(named)))
}

/// `header` without `pub`, `pub(crate)`, `pub(super)` or `pub(in path)` in front.
fn strip_visibility(header: &str) -> &str {
    let Some(rest) = header.strip_prefix("pub") else {
        return header;
    };
    match rest.strip_prefix('(') {
        Some(inner) => inner
            .split_once(')')
            .map_or(header, |(_, r)| r.trim_start()),
        None => rest.strip_prefix(' ').unwrap_or(header),
    }
}

/// `text` after the generics `<...>` it starts with, if any.
fn skip_generics(text: &str) -> &str {
    if !text.starts_with('<') {
        return text;
    }
    let mut depth = 0usize;
    for (i, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return text.get(i + 1..).unwrap_or_default();
                }
            }
            _ => {}
        }
    }
    ""
}
