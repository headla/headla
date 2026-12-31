//! Reading Rust source as text for the date scan: groups, statements, calls and `let` bindings. No parser: the scan only needs the shapes
//! that a date takes on its way to the screen.

pub(super) fn word_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Where `word` stands in `text` as a whole word.
pub(super) fn words<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    text.match_indices(word)
        .map(|(at, _)| at)
        .filter(move |&at| {
            let b = text.as_bytes();
            (at == 0 || !word_char(b[at - 1]))
                && !matches!(b.get(at + word.len()), Some(&c) if word_char(c))
        })
}

/// Does `code` name `word`, defined, imported by `use` or reached by a path?
pub(super) fn applies(code: &str, word: &str) -> bool {
    let uses = code
        .split("use ")
        .skip(1)
        .filter_map(|u| u.split(';').next());
    code.contains(&format!("fn {word}("))
        || code.contains(&format!("::{word}("))
        || uses.into_iter().any(|u| words(u, word).next().is_some())
}

/// The end of the call or group whose `(` or `{` stands at `open`.
pub(super) fn close_of(code: &str, open: usize) -> usize {
    let mut depth = 0;
    for (i, &b) in code.as_bytes().iter().enumerate().skip(open) {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    code.len()
}

/// The start of the statement at `pos` (after `;`, and after `,` when `commas`), or of the group that holds it.
pub(super) fn start_of(code: &str, pos: usize, commas: bool) -> usize {
    let mut depth = 0;
    for (i, &b) in code.as_bytes()[..pos].iter().enumerate().rev() {
        match b {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' if depth == 0 => return i + 1,
            b'(' | b'[' | b'{' => depth -= 1,
            b';' if depth == 0 => return i + 1,
            b',' if depth == 0 && commas => return i + 1,
            _ => {}
        }
    }
    0
}

/// The end of the statement from `pos` on, bounded as [`start_of`].
pub(super) fn end_of(code: &str, pos: usize, commas: bool) -> usize {
    let mut depth = 0;
    for (i, &b) in code.as_bytes().iter().enumerate().skip(pos) {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth == 0 => return i,
            b')' | b']' | b'}' => depth -= 1,
            b';' if depth == 0 => return i,
            b',' if depth == 0 && commas => return i,
            _ => {}
        }
    }
    code.len()
}

/// The name before the opener at `open`.
pub(super) fn name_before(code: &str, open: usize) -> &str {
    let head = code[..open].trim_end();
    let from = head
        .bytes()
        .rposition(|b| !word_char(b))
        .map_or(0, |i| i + 1);
    &head[from..]
}

/// Is the value at `pos` inside an isolator, or in a statement part (up to commas) that names one?
pub(super) fn isolated(code: &str, pos: usize, names: &[String]) -> bool {
    let narrow = &code[start_of(code, pos, true)..end_of(code, pos, true)];
    let named = |text: &str| names.iter().any(|n| words(text, n).next().is_some());
    if named(narrow) {
        return true;
    }
    let mut depth = 0;
    for (i, &b) in code.as_bytes()[..pos].iter().enumerate().rev() {
        match b {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' if depth > 0 => depth -= 1,
            b'(' | b'[' | b'{' if named(name_before(code, i)) => return true,
            b';' if depth == 0 => return false,
            _ => {}
        }
    }
    false
}

/// Is the value `at..end` drawn as it stands: a pair's value `(label, value)`, or a child block `{ value }` of an element (not the block of an
/// `else`, a closure, a match arm or a function, whose value goes on)?
pub(super) fn is_pair_value_or_block(code: &str, at: usize, end: usize) -> bool {
    let (before, after) = (code[..at].trim_end(), code[end..].trim_start());
    let open = start_of(code, at, false).saturating_sub(1);
    // A pair is drawn when it is a row of a list (`vec![(label, value)]`) or goes into one (`push((label, value))`, `Some((label, value))`);
    // a pair that a `let` takes apart or a block returns goes on.
    let row_of = |at: usize| {
        let parent = start_of(code, at, false).saturating_sub(1);
        match code.as_bytes().get(parent) {
            Some(b'[') => true,
            Some(b'(') => ["push", "Some"].contains(&name_before(code, parent)),
            _ => false,
        }
    };
    let tuple = code.as_bytes().get(open) == Some(&b'(')
        && name_before(code, open).is_empty()
        && !code[..open].ends_with('!')
        && row_of(open);
    let child = before.strip_suffix('{').is_some_and(|head| {
        head.trim_end()
            .chars()
            .next_back()
            .is_none_or(|c| "{}\",:;".contains(c))
    });
    (before.ends_with(',') && after.starts_with(')') && tuple) || (child && after.starts_with('}'))
}

/// Is `at` inside a string literal of its line?
pub(super) fn in_string(code: &str, at: usize) -> bool {
    let line = &code[code[..at].rfind('\n').map_or(0, |n| n + 1)..at];
    line.matches('"').count() % 2 == 1
}

/// The names a `let` statement binds, each with the text that makes it: a tuple of names takes a tuple of values one by one.
pub(super) fn bound(statement: &str) -> Vec<(String, String)> {
    let Some((pattern, value)) = statement
        .trim_start()
        .strip_prefix("let ")
        .and_then(|s| s.split_once(" = "))
    else {
        return vec![];
    };
    let names = |p: &str| -> Vec<String> {
        p.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|w| {
                !w.is_empty()
                    && *w != "mut"
                    && w.starts_with(|c: char| c.is_lowercase() || c == '_')
            })
            .map(str::to_string)
            .collect()
    };
    let (pattern, value) = (pattern.trim(), value.trim());
    if pattern.starts_with('(') && value.starts_with('(') {
        let inner = &value[1..close_of(value, 0).saturating_sub(1)];
        let parts: Vec<&str> = split_top(inner);
        let pats = split_top(&pattern[1..pattern.len() - 1]);
        if parts.len() == pats.len() {
            return pats
                .iter()
                .zip(parts)
                .flat_map(|(p, v)| names(p).into_iter().map(move |n| (n, v.to_string())))
                .collect();
        }
    }
    names(pattern)
        .into_iter()
        .map(|n| (n, value.to_string()))
        .collect()
}

/// `text` cut at its commas outside any group.
pub(super) fn split_top(text: &str) -> Vec<&str> {
    let (mut parts, mut from, mut depth) = (vec![], 0, 0);
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                parts.push(&text[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[from..]);
    parts
}

/// The end of the method calls that follow a value (`.unwrap_or_default()`), which still is the same value.
pub(super) fn chain_end(code: &str, mut end: usize) -> usize {
    while let Some(rest) = code[end..].strip_prefix('.') {
        let name = rest.bytes().take_while(|&b| word_char(b)).count();
        if rest.as_bytes().get(name) != Some(&b'(') {
            break;
        }
        let next = close_of(code, end);
        assert!(next > end, "the reader stands still at {end}");
        end = next;
    }
    end
}

/// Every call of `name` in `code`: where it starts and ends. Not a method, not a definition; a formatter only as `dates::name(` or bare.
pub(super) fn calls(code: &str, name: &str, formatter: bool) -> Vec<(usize, usize)> {
    code.match_indices(&format!("{name}("))
        .map(|(at, _)| at)
        .filter(|&at| {
            let before = &code[..at];
            let path_ok = !before.ends_with("::") || !formatter || before.ends_with("dates::");
            !before.ends_with('.')
                && !before.ends_with("fn ")
                && !before.ends_with(|c: char| word_char(c as u8))
                && path_ok
        })
        .map(|at| {
            let path = code[..at]
                .bytes()
                .rev()
                .take_while(|&b| word_char(b) || b == b':')
                .count();
            (at - path, chain_end(code, close_of(code, at)))
        })
        .collect()
}
