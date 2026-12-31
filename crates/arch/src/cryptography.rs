//! `docs/security/cryptography.md` is the one list of the keys and algorithms of Headla (issue #1507; OWASP ASVS 5.0.0 V11.1.1 and
//! V11.1.2). [`problems`] compares it with the code: each purpose that a key is derived for (`purposes`), each library and each call
//! of MD5 in the SQL has its row, and no row speaks of something that is gone. A library that does cryptography or rests on one that does
//! stands with its algorithms; every other direct dependency stands in the table of those without, so a new one is always looked at.

use crate::comments::{sql_pieces, without_rust_comments, without_sql_comments};
use crate::docs::{first_column, rows};
use crate::gated_code::{production, scanned, test_only};
use purposes::{other_derivations, purposes};
use std::collections::{BTreeMap, BTreeSet};

mod purposes;

/// The page, relative to the root.
pub const PAGE: &str = "docs/security/cryptography.md";

/// The sections of the page whose tables are compared; the first column names the purpose, the library or the file.
const PURPOSES: &str = "Keys made from the server secret";
const LIBRARIES: &str = "Algorithms by library";
const OTHERS: &str = "Libraries without cryptography";
const MD5: &str = "MD5 in the database";

/// The SQL functions that take the name of a hash as text.
const BY_NAME: [&str; 3] = ["digest", "hmac", "gen_salt"];

/// The building blocks of cryptography: a crate that is one of these, or needs one, does cryptography.
const BLOCKS: [&str; 12] = [
    "aead",
    "aws-lc-rs",
    "cipher",
    "constant_time_eq",
    "digest",
    "hmac",
    "native-tls",
    "openssl",
    "password-hash",
    "ring",
    "rustls",
    "signature",
];

/// Crates that hash, sign or make random values without one of [`BLOCKS`]. Only a direct dependency counts: many crates need `uuid` or
/// `rand` for something else.
const ALONE: [&str; 9] = [
    "blake3",
    "getrandom",
    "hmac-sha256",
    "libsodium-sys",
    "md5",
    "orion",
    "rand",
    "sha1_smol",
    "uuid",
];

/// The production code of the Rust files of `files` without comments, and the other files (SQL) without theirs.
fn code(files: &[(String, String)]) -> Vec<(&str, String)> {
    let tests = test_only(files);
    let read = files.iter().filter(|(p, _)| scanned(p, &tests, &[]));
    read.filter_map(|(path, text)| {
        let code = if path.ends_with(".rs") {
            without_rust_comments(&production(text))
        } else if path.ends_with(".sql") {
            without_sql_comments(text)
        } else {
            return None;
        };
        Some((path.as_str(), code))
    })
    .collect()
}

/// The own arguments of a call whose name (perhaps in double quotes) ends right before `after`; none when no call follows. What stands in
/// the brackets of a call among them is left out, but not what brackets only group or cast. Of the quoted texts only the name of MD5 and
/// the empty one (a doubled quote, inside a text that is SQL itself) are kept, and a quoted name becomes an `x`.
fn own_arguments(after: &str) -> Option<String> {
    let after = after.strip_prefix('"').unwrap_or(after);
    let inside = after.trim_start().strip_prefix('(')?;
    // For each open bracket, whether its content belongs to the call.
    let (mut open, mut own) = (vec![], String::new());
    for piece in sql_pieces(inside) {
        let belongs = open.last().copied().unwrap_or(true);
        match piece {
            "(" => open.push(belongs && !names_a_call(&own)),
            ")" if open.is_empty() => break,
            ")" => {
                open.pop();
            }
            _ if !belongs => {}
            "''" | "'md5'" | "e'md5'" => own.push_str(piece),
            _ if piece.starts_with('"') => own.push('x'),
            _ if piece.starts_with('\'') || piece.starts_with("e'") => own.push(' '),
            _ => own.push_str(piece),
        }
    }
    Some(own)
}

/// Whether a bracket after `before` opens the arguments of a call: a word other than `cast` stands there.
fn names_a_call(before: &str) -> bool {
    let word = before
        .trim_end()
        .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
        .next();
    word.is_some_and(|w| !matches!(w, "" | "cast"))
}

/// How many calls of MD5 each file has, by its own name or by that of a function of [`BY_NAME`]; a file without one is left out.
fn md5_calls(code: &[(&str, String)]) -> BTreeMap<String, String> {
    let count = |text: &str| {
        // A quote inside a Rust text is written with a backslash.
        let text = text.to_lowercase().replace("\\\"", "\"");
        let calls = |name: &str| -> Vec<String> {
            let ends = text.match_indices(name).map(|(at, _)| at + name.len());
            ends.filter_map(|end| own_arguments(&text[end..])).collect()
        };
        let by_name = BY_NAME.iter().flat_map(|name| calls(name));
        // `'md5'` also stands in `''md5''`, and `$md5$` in `$$md5$$` and `$tag$md5$tag$`.
        let md5 = |own: &String| own.contains("'md5'") || own.contains("$md5$");
        calls("md5").len() + by_name.filter(md5).count()
    };
    code.iter()
        .map(|(path, text)| (path.to_string(), count(text)))
        .filter(|(_, calls)| *calls > 0)
        .map(|(path, calls)| (path, calls.to_string()))
        .collect()
}

/// What `Cargo.lock` says: the direct dependencies of our own crates (the packages without a source) on others, and what each crate needs.
fn dependencies(lock: &str) -> (BTreeSet<&str>, BTreeMap<&str, BTreeSet<&str>>) {
    let (mut direct, mut own, mut needs) = (BTreeSet::new(), BTreeSet::new(), BTreeMap::new());
    for package in lock.split("[[package]]").skip(1) {
        let name = package.split('"').nth(1).unwrap_or_default();
        let list = package.split_once("dependencies = [").map_or("", |p| p.1);
        let list = list.split('"').skip(1).step_by(2);
        let of_it: BTreeSet<&str> = list.filter_map(|d| d.split(' ').next()).collect();
        if !package.contains("\nsource = ") {
            direct.extend(&of_it);
            own.insert(name);
        }
        let all: &mut BTreeSet<&str> = needs.entry(name).or_default();
        all.extend(of_it);
    }
    (direct.difference(&own).copied().collect(), needs)
}

/// The direct dependencies that do cryptography: one of [`BLOCKS`] or of [`ALONE`], or a crate that needs one itself or through one crate between
/// (`sqlx` is only a front of `sqlx-core`).
fn libraries<'a>(
    direct: &BTreeSet<&'a str>,
    needs: &BTreeMap<&str, BTreeSet<&str>>,
) -> BTreeSet<&'a str> {
    let block = |name: &str| BLOCKS.contains(&name);
    let needed = |name: &str| needs.get(name).into_iter().flatten();
    let near = |name: &str| block(name) || needed(name).any(|n| block(n));
    let does = |name: &&str| ALONE.contains(name) || near(name) || needed(name).any(|n| near(n));
    direct.iter().copied().filter(does).collect()
}

/// Where the two tables of libraries and the direct dependencies in `lock` disagree.
fn library_problems(lock: &str, page: &str) -> Vec<String> {
    let (direct, needs) = dependencies(lock);
    let does = libraries(&direct, &needs);
    let (listed, others) = (first_column(page, LIBRARIES), first_column(page, OTHERS));
    let has_row = |l: &str| listed.contains(l) || (others.contains(l) && !does.contains(l));
    let missing = direct.iter().filter(|l| !has_row(l));
    let mut found: Vec<String> = missing
        .map(|l| format!("{PAGE}: no row for the library {l}"))
        .collect();
    let gone = listed
        .union(&others)
        .filter(|l| !direct.contains(l.as_str()));
    found.extend(gone.map(|l| format!("{PAGE}: Headla does not use the library {l}")));
    let twice = listed.intersection(&others);
    found.extend(twice.map(|l| format!("{PAGE}: the library {l} is in both tables")));
    found
}

/// Where the page and the code (path relative to the root, text) disagree, one message each: `Cargo.lock`, [`PAGE`], the Rust sources and
/// the migrations are read.
pub fn problems(files: &[(String, String)]) -> Vec<String> {
    let text_of = |wanted: &str| {
        let file = files.iter().find(|(path, _)| path == wanted);
        file.map_or("", |(_, text)| text.as_str())
    };
    let (page, code, mut found) = (text_of(PAGE), code(files), vec![]);

    found.extend(other_derivations(&code));
    let (used, listed) = (purposes(&code, &mut found), first_column(page, PURPOSES));
    let missing = used.difference(&listed);
    found.extend(missing.map(|p| format!("{PAGE}: no row for the purpose {p}")));
    let gone = listed.difference(&used);
    found.extend(gone.map(|p| format!("{PAGE}: no key has the purpose {p}")));

    found.extend(library_problems(text_of("Cargo.lock"), page));

    let row = |cells: Vec<&str>| {
        let file = cells.first()?.strip_prefix('`')?.strip_suffix('`')?;
        Some((file.to_string(), cells.get(1)?.to_string()))
    };
    let listed: BTreeMap<String, String> = rows(page, MD5).into_iter().filter_map(row).collect();
    let used = md5_calls(&code);
    let paths: BTreeSet<&String> = used.keys().chain(listed.keys()).collect();
    for path in paths {
        let calls = |of: &BTreeMap<String, String>| of.get(path).cloned().unwrap_or("0".into());
        let (used, listed) = (calls(&used), calls(&listed));
        if used != listed {
            found.push(format!(
                "{path}: {used} calls of md5, and {PAGE} names {listed}"
            ));
        }
    }
    found
}
