//! The duplication rule (issue #503): a block of at least [`MIN_TOKENS`] tokens over at least [`MIN_LINES`] lines that
//! appears more than once is a copy, in the Rust crates, the admin, its styles and the scripts of both. Comments and white space do
//! not count: a copy's size is the number of distinct lines that hold its tokens (issue #611), so a comment or a blank line
//! inside it never changes it. The copies of today are the baseline `baselines/duplication.txt`: its total of duplicated
//! lines, and one line per file that holds a copied block, with a fingerprint of the block's tokens, so a new, grown or
//! swapped copy fails (see [`ledger`]). Test fixtures, generated and vendored files are left out by the reviewed list `duplication-excluded.txt` (see
//! [`excluded`]). What a union merge of the baseline spoils, [`repair`] sets right (issue #842).

pub mod excluded;
mod ledger;
mod matcher;
mod repair;
mod tokens;

pub use ledger::check;
pub use repair::repair;
pub(crate) use tokens::{tokens, Lang, Token};

use crate::source_scan::files;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The fewest tokens a copy has.
pub const MIN_TOKENS: usize = 50;
/// The fewest lines that hold a copy's tokens.
pub const MIN_LINES: usize = 6;

/// Where a block is: the file and its first and last line (from 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The file, relative to the root.
    pub path: String,
    /// The first line of the block.
    pub from: usize,
    /// The last line of the block: where its last token ends, so a text literal over several lines counts whole.
    pub to: usize,
    /// The distinct lines that hold the block's tokens; read it with [`Place::lines`].
    lines: usize,
}

/// A block that appears twice: `copy` repeats `first`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Duplicate {
    /// Where the block appears first.
    pub first: Place,
    /// The later appearance.
    pub copy: Place,
    /// A fingerprint of the copied tokens: the same block has the same one wherever it moves in its files.
    pub block: u32,
}

impl std::fmt::Display for Duplicate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (a, b) = (&self.first, &self.copy);
        write!(
            f,
            "{}:{}-{} repeats {}:{}-{}",
            b.path, b.from, b.to, a.path, a.from, a.to
        )
    }
}

impl Duplicate {
    /// The lines that hold the copy's tokens.
    pub fn lines(&self) -> usize {
        self.copy.lines()
    }
}

impl Place {
    /// The lines that hold the block's tokens (issue #611): a comment or a blank line inside the block does not count.
    pub fn lines(&self) -> usize {
        self.lines
    }
}

/// The copies among `sources` (path, text); `.rs` is read as Rust, `.js` and `.mjs` as a script, `.css` as CSS. A file of
/// any other kind is an error.
pub fn find(sources: &[(String, String)]) -> Result<Vec<Duplicate>, String> {
    let read = sources
        .iter()
        .map(|(path, text)| Ok(tokens::tokens(text, tokens::Lang::of(path)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let mut ids: HashMap<&str, u32> = HashMap::new();
    let numbered: Vec<Vec<u32>> = read
        .iter()
        .map(|file| {
            file.iter()
                .map(|t| {
                    let next = u32::try_from(ids.len()).unwrap_or(u32::MAX);
                    *ids.entry(t.text.as_str()).or_insert(next)
                })
                .collect()
        })
        .collect();
    let place = |span: matcher::Span| {
        let block = &read[span.file][span.start..span.start + span.len];
        Place {
            path: sources[span.file].0.clone(),
            from: block.first().map_or(0, |t| t.line),
            to: block.last().map_or(0, last_line),
            lines: token_lines(block),
        }
    };
    // The line limit applies while matching, so a run too short to count never blocks a copy that overlaps it.
    let long = |s: matcher::Span| place(s).lines() >= MIN_LINES;
    Ok(
        matcher::copies(&numbered, MIN_TOKENS, |f| long(f.first) && long(f.copy))
            .into_iter()
            .map(|f| Duplicate {
                first: place(f.first),
                copy: place(f.copy),
                block: fingerprint(&read[f.copy.file][f.copy.start..f.copy.start + f.copy.len]),
            })
            .collect(),
    )
}

/// The line a token ends on: a text literal written over several lines ends below the line it starts on.
fn last_line(t: &tokens::Token) -> usize {
    t.line + t.text.matches('\n').count()
}

/// The distinct lines that hold the tokens, with every line of a token written over several (a long string). The tokens come
/// in the order of the file, so each one starts on or after the last line counted.
fn token_lines(block: &[tokens::Token]) -> usize {
    let mut counted = 0;
    let mut last = 0;
    for t in block {
        let end = last_line(t);
        let from = t.line.max(last + 1);
        if from <= end {
            counted += end + 1 - from;
            last = end;
        }
    }
    counted
}

/// FNV-1a over the texts of the tokens, folded to 32 bits.
fn fingerprint(tokens: &[tokens::Token]) -> u32 {
    let hash = tokens
        .iter()
        .flat_map(|t| t.text.bytes().chain([0]))
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    u32::try_from((hash ^ (hash >> 32)) & 0xffff_ffff).unwrap_or_default()
}

/// One baseline entry per file that holds a copied block: `<path>: block <fingerprint>`, with `, <n> times` when the file
/// holds it more than once. The key is the block and each file it is in, not the pair the finder matched or its lines: when
/// one copy of a block in three files goes, only that file's line goes, and a re-wrap that keeps the tokens keeps the key.
pub fn entries(found: &[Duplicate]) -> Vec<String> {
    let mut places: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for d in found {
        for (key, from) in keys_of(d) {
            places.entry(key).or_default().insert(from);
        }
    }
    places
        .into_iter()
        .map(|(key, at)| match at.len() {
            1 => key,
            n => format!("{key}, {n} times"),
        })
        .collect()
}

/// The two entries of one copy, as [`entries`] counts them (without the number of times), each with the first line of its
/// place, so the same place found in two pairs counts once.
pub(crate) fn keys_of(d: &Duplicate) -> [(String, usize); 2] {
    [&d.first, &d.copy].map(|p| (format!("{}: block {:08x}", p.path, d.block), p.from))
}

/// The duplicated lines of all copies: the figure the baseline may only lower.
pub fn total_lines(found: &[Duplicate]) -> usize {
    found.iter().map(Duplicate::lines).sum()
}

/// The files the rule reads: every `.rs`, `.js` and `.mjs` file of the crates and the admin and every `.css` file of the
/// admin, without the paths of the excluded list. An excluded list that cannot be read or has a bad line is an error.
pub fn sources() -> Result<Vec<(String, String)>, String> {
    let skip = excluded::list()?;
    let mut all = files("crates", &["rs", "js", "mjs"]);
    all.extend(files("admin", &["rs", "css", "js", "mjs"]));
    all.retain(|(p, _)| !skip.iter().any(|(x, _)| excluded::covers(x, p)));
    all.sort();
    Ok(all)
}
