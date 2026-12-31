//! Reading Rust source for the icon-button scan: strings, character literals, braces and properties.

/// Words that open a brace which is not an element.
const KEYWORDS: [&str; 6] = ["else", "loop", "move", "unsafe", "async", "try"];

/// The word just before the brace that opens at `at`.
pub fn word_before(text: &str, at: usize) -> String {
    let head = text[..at].trim_end();
    let start = head
        .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map_or(0, |i| i + 1);
    head[start..].to_string()
}

/// Is the brace at `at` the start of an element (`button { … }`, `PopoverButton { … }`)? A name that begins a list of attributes or
/// children (after `{`, `,`, `(`, `;`, `}` or nothing) does; the end of an `if x {` or `match y {` header does not.
pub fn is_element(text: &str, at: usize) -> bool {
    let name = word_before(text, at);
    let head = text[..at].trim_end();
    let before = head[..head.len() - name.len()].trim_end();
    !name.is_empty()
        && !KEYWORDS.contains(&name.as_str())
        && before
            .chars()
            .next_back()
            .is_none_or(|c| "{,(;}".contains(c))
}

/// Skip the string literal that starts at `i`: the position after it.
pub fn skip_string(b: &[u8], mut i: usize) -> usize {
    let raw = i >= 2 && b[i - 1] == b'#' && b[i - 2] == b'r';
    i += 1;
    while i < b.len() {
        match b[i] {
            b'\\' if !raw => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    b.len()
}

/// The position after the character literal that starts at `i` (`'{'`, `'⌘'`), or None when the quote is not one (a lifetime `'a`).
pub fn char_literal_end(text: &str, i: usize) -> Option<usize> {
    let c = text.get(i + 1..)?.chars().next()?;
    let end = i + 1 + c.len_utf8();
    (c != '\\' && text[end..].starts_with('\'')).then_some(end + 1)
}

/// Where the scan goes on when position `i` is not the start of code: inside a character (the next byte), or a character literal (after
/// it). None when `i` is code.
pub fn step_over(text: &str, i: usize) -> Option<usize> {
    if !text.is_char_boundary(i) {
        return Some(i + 1);
    }
    if text.as_bytes()[i] == b'\'' {
        return char_literal_end(text, i);
    }
    None
}

/// The position after the `}` that closes the `{` at `open` (or the `)` that closes a `(`), or the end of the text.
pub fn after_matching(text: &str, open: usize) -> usize {
    let b = text.as_bytes();
    let (opens, closes) = if b.get(open) == Some(&b'(') {
        (b'(', b')')
    } else {
        (b'{', b'}')
    };
    let (mut depth, mut i) = (0usize, open);
    while i < b.len() {
        if let Some(next) = step_over(text, i) {
            i = next;
            continue;
        }
        match b[i] {
            b'"' => {
                i = skip_string(b, i);
                continue;
            }
            c if c == opens => depth += 1,
            c if c == closes => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    b.len()
}

/// The characters of `text` that are code, each with its position: a string or character literal gives its opening quote only.
pub fn code_chars(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut code_from = 0;
    text.char_indices().filter(move |&(i, c)| {
        if i < code_from {
            return false;
        }
        match c {
            '"' => code_from = skip_string(text.as_bytes(), i),
            '\'' => code_from = char_literal_end(text, i).unwrap_or(i),
            _ => {}
        }
        true
    })
}

/// The parts of `text` between the commas that stand in no string, character literal or bracket.
pub fn parts(text: &str) -> Vec<&str> {
    let (mut found, mut start, mut depth) = (vec![], 0, 0usize);
    for (i, c) in code_chars(text) {
        match c {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                found.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    found.push(&text[start..]);
    found
}

/// Does the element text `own` (from its `{` on) set the property `name`, matched as a whole word (`label:`, not `sublabel:` or `label::of`)?
pub fn has_property(own: &str, name: &str) -> bool {
    parts(own.strip_prefix('{').unwrap_or(own))
        .iter()
        .filter_map(|part| part.trim_start().strip_prefix(name))
        .any(|rest| rest.trim_start().starts_with(':') && !rest.starts_with("::"))
}
