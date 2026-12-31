//! Which lines of a Rust file go on inside a string literal or block comment (issue #959). rustfmt leaves such a
//! line as it is, so it can start at column 0 inside an `impl` or module: it is never the header of the block
//! around a `fn`, nor the end of a gated item.

/// Where a line ends: in code, in a string (`Some(n)` for a raw string closed by `"` and `n` hashes), or in a
/// block comment.
#[derive(Clone, Copy, PartialEq)]
enum State {
    Code,
    Str(Option<usize>),
    Comment,
}

/// For each line of `lines`, whether it starts inside a string literal or block comment.
pub fn continued_lines(lines: &[&str]) -> Vec<bool> {
    let mut state = State::Code;
    lines
        .iter()
        .map(|line| {
            let inside = state != State::Code;
            state = scan_line(line, state);
            inside
        })
        .collect()
}

/// The state at the end of `line` when it starts in `state`.
fn scan_line(line: &str, mut state: State) -> State {
    let chars: Vec<char> = line.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        (state, at) = step(&chars, at, state);
    }
    state
}

/// The state after the text at `at` and the index of the next character to read.
fn step(chars: &[char], at: usize, state: State) -> (State, usize) {
    let next = |k: usize| chars.get(at + k).copied();
    match state {
        State::Comment if next(0) == Some('*') && next(1) == Some('/') => (State::Code, at + 2),
        State::Comment => (state, at + 1),
        State::Str(None) => match next(0) {
            Some('\\') => (state, at + 2),
            Some('"') => (State::Code, at + 1),
            _ => (state, at + 1),
        },
        State::Str(Some(hashes)) if next(0) == Some('"') && closes(chars, at + 1, hashes) => {
            (State::Code, at + 1 + hashes)
        }
        State::Str(Some(_)) => (state, at + 1),
        State::Code => code_step(chars, at),
    }
}

/// [`step`] in code: a line comment ends the line; a block comment, string or raw string opens; a character
/// literal (`'"'`, `'\''`) is skipped whole, a lifetime (`'a`) by its quote.
fn code_step(chars: &[char], at: usize) -> (State, usize) {
    let next = |k: usize| chars.get(at + k).copied();
    match (next(0), next(1)) {
        (Some('/'), Some('/')) => (State::Code, chars.len()),
        (Some('/'), Some('*')) => (State::Comment, at + 2),
        (Some('"'), _) => (State::Str(None), at + 1),
        (Some('r'), Some('"' | '#')) => raw_open(chars, at + 1),
        (Some('\''), Some('\\')) => {
            let end = chars.iter().skip(at + 3).position(|&c| c == '\'');
            (State::Code, end.map_or(chars.len(), |n| at + 4 + n))
        }
        (Some('\''), _) if next(2) == Some('\'') => (State::Code, at + 3),
        _ => (State::Code, at + 1),
    }
}

/// After the `r` at `at - 1`: a raw string when `#`s and then `"` follow (`r#ident` is a raw name, no string).
fn raw_open(chars: &[char], at: usize) -> (State, usize) {
    let hashes = chars.iter().skip(at).take_while(|&&c| c == '#').count();
    match chars.get(at + hashes) {
        Some('"') => (State::Str(Some(hashes)), at + hashes + 1),
        _ => (State::Code, at),
    }
}

/// Whether `hashes` hashes follow at `at`, closing a raw string.
fn closes(chars: &[char], at: usize, hashes: usize) -> bool {
    (0..hashes).all(|k| chars.get(at + k) == Some(&'#'))
}
