//! The text of a PIN: what a box takes, what a paste or an autofill puts in, and where the focus
//! goes next. Pure code, unit-tested.

/// The characters of `text` a PIN takes (digits only, or letters and digits), at most `len`.
pub fn clean(text: &str, len: usize, numeric: bool) -> Vec<char> {
    text.chars()
        .filter(|c| {
            if numeric {
                c.is_ascii_digit()
            } else {
                c.is_ascii_alphanumeric()
            }
        })
        .take(len)
        .collect()
}

/// `code` with `typed` written from box `at` on (a pasted or autofilled whole code fills every
/// box, a single character one box), and the box the focus goes to next (`len` for "all full").
pub fn put(code: &str, at: usize, typed: &[char], len: usize) -> (String, usize) {
    let mut chars: Vec<char> = code.chars().collect();
    chars.resize(len.max(chars.len()), ' ');
    if typed.is_empty() {
        chars[at.min(len - 1)] = ' ';
        return (finish(chars), at);
    }
    let start = if typed.len() >= len { 0 } else { at };
    for (k, c) in typed.iter().enumerate() {
        if start + k < len {
            chars[start + k] = *c;
        }
    }
    (finish(chars), (start + typed.len()).min(len))
}

/// The code without the gaps a cleared box leaves at the end.
fn finish(mut chars: Vec<char>) -> String {
    while chars.last() == Some(&' ') {
        chars.pop();
    }
    chars.into_iter().collect()
}

/// The character in box `i` ("" when empty or a gap).
pub fn at(code: &str, i: usize) -> String {
    code.chars()
        .nth(i)
        .filter(|c| *c != ' ')
        .map(String::from)
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "code_tests.rs"]
mod tests;
