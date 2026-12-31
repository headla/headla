//! Find the blocks that appear more than once. Every window of [`super::MIN_TOKENS`] tokens is hashed, and the first
//! [`MAX_PLACES`] places of each hash are kept; a window seen before starts a copy of the kept place that agrees with it for
//! the most tokens. The cap bounds the time: a window repeated k times costs k tries of at most [`MAX_PLACES`] places, not
//! k² (issue #731).

use std::collections::HashMap;

/// The most places of one hash that are kept and tried.
pub const MAX_PLACES: usize = 16;

/// A run of tokens: the file (its index) and the first token and the number of tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// The index of the file.
    pub file: usize,
    /// The first token.
    pub start: usize,
    /// The number of tokens.
    pub len: usize,
}

/// A copy: `copy` repeats `first`, token for token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// Where the block appears first.
    pub first: Span,
    /// The later appearance.
    pub copy: Span,
}

/// The copies among `files` (each a list of token ids) of at least `window` tokens that `keep` accepts. A window opens a
/// copy of the earlier place that agrees with it for the most tokens (the first such place on a tie). A kept copy is not
/// followed by another over its own tokens: the next one may open only past its end, so no line is counted twice. A run
/// that `keep` refuses blocks nothing.
pub fn copies(files: &[Vec<u32>], window: usize, keep: impl Fn(&Found) -> bool) -> Vec<Found> {
    let mut seen: HashMap<u64, Vec<(usize, usize)>> = HashMap::new();
    let mut out = vec![];
    for (file, ids) in files.iter().enumerate() {
        let mut free = 0;
        for start in 0..(ids.len() + 1).saturating_sub(window) {
            let places = seen.entry(hash(&ids[start..start + window])).or_default();
            let here = Span {
                file,
                start,
                len: window,
            };
            if let Some(found) = (start >= free)
                .then(|| longest(files, places, here, &keep))
                .flatten()
            {
                free = start + found.copy.len;
                out.push(found);
            }
            if places.len() < MAX_PLACES {
                places.push((file, start));
            }
        }
    }
    out
}

/// Of the earlier `places` with the same hash as the window `here`, the copy that `keep` accepts and runs for the most
/// tokens (the first on a tie).
fn longest(
    files: &[Vec<u32>],
    places: &[(usize, usize)],
    here: Span,
    keep: &impl Fn(&Found) -> bool,
) -> Option<Found> {
    let window = |file: usize, start: usize| &files[file][start..start + here.len];
    let mut best: Option<Found> = None;
    for &(f, s) in places {
        if !apart(f, s, here.file, here.start, here.len)
            || window(f, s) != window(here.file, here.start)
        {
            continue;
        }
        let found = pair(f, s, here.file, here.start, extent(files, f, s, here));
        if keep(&found) && best.is_none_or(|b| found.copy.len > b.copy.len) {
            best = Some(found);
        }
    }
    best
}

/// How many tokens `here` agrees with `f` from `s`, without the first appearance reaching into the copy.
fn extent(files: &[Vec<u32>], f: usize, s: usize, here: Span) -> usize {
    let limit = if f == here.file {
        here.start - s
    } else {
        usize::MAX
    };
    files[f][s..]
        .iter()
        .zip(&files[here.file][here.start..])
        .take(limit)
        .take_while(|(a, b)| a == b)
        .count()
}

/// A copy of `len` tokens: `file` from `start` repeats `f` from `s`.
fn pair(f: usize, s: usize, file: usize, start: usize, len: usize) -> Found {
    let span = |file, start| Span { file, start, len };
    Found {
        first: span(f, s),
        copy: span(file, start),
    }
}

/// Two windows that do not overlap (in different files, or far enough apart in one).
fn apart(f: usize, s: usize, file: usize, start: usize, window: usize) -> bool {
    f != file || s + window <= start
}

/// A hash of a window of token ids (FNV-1a over the ids).
fn hash(ids: &[u32]) -> u64 {
    ids.iter().fold(0xcbf2_9ce4_8422_2325, |h, id| {
        (h ^ u64::from(*id)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
#[path = "matcher_tests.rs"]
mod tests;
