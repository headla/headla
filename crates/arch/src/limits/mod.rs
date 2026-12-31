//! The limits of the product code as numbers, for the test that holds `docs/limits.md` to them (issue #1509).
//!
//! A limit is a constant. [`constants`] reads each one from the source with its value, a time in seconds, and [`page`] compares the page
//! with them. A constant is named by its place: `core::items::query::MAX_LIMIT` stands in `crates/core/src/items/query.rs`, and
//! `admin::…` in `admin/src`.

pub mod messages;
pub mod page;

use crate::comments::without_rust_comments;
use crate::gated_code::{production, scanned, test_only};
use std::collections::BTreeMap;

/// One constant of the product code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Constant {
    /// Is it `pub`, for every crate?
    pub public: bool,
    /// Its number, a time in seconds. None when it is no whole number written as one, or when the same name has several in one file.
    pub value: Option<u64>,
}

/// The public constants whose name says that they are a limit, and that `docs/limits.md` leaves out: (the constant, why).
pub const INTERNAL: &[(&str, &str)] = &[
    (
        "admin::components::data::data_table::columns::MAX_WIDTH",
        "the width of a column on the screen, in pixels: the look of a table",
    ),
    (
        "admin::features::access::pages::roles::fill_options::MOST_REACH",
        "how many choices a menu of the admin loads; the API has its own limit",
    ),
    (
        "admin::features::items::pages::content::everything::MOST",
        "up to how many matches a list of the admin offers to select all; the API has its own limit",
    ),
    (
        "admin::features::items::pages::content::filters::LAST_DAYS",
        "the name of a filter, no number",
    ),
    (
        "admin::features::model::pages::model::index_fields::MOST_FIELDS",
        "the boxes of a form of the admin; the server checks `core::model::index::MOST_FIELDS`",
    ),
    (
        "cache::CACHE_TTL_SECS",
        "how long an unused entry stays in Redis; a write replaces it at once, and no caller is refused by it",
    ),
    (
        "cache::SNAPSHOT_TTL_SECS",
        "how long an unused entry stays in Redis; a change of the model or the access replaces it at once",
    ),
    (
        "core::activity::log::MAX_LOG_TEXT",
        "where a text is cut in the server log; no request is refused by it",
    ),
    (
        "core::auth::account_lock::MINUTES",
        "from which to which number a setting goes; `docs/auth-security.md` states both",
    ),
    (
        "core::auth::session_settings::ABSOLUTE_DAYS",
        "from which to which number a setting goes; `docs/auth-security.md` states both",
    ),
    (
        "core::auth::session_settings::IDLE_HOURS",
        "from which to which number a setting goes; `docs/auth-security.md` states both",
    ),
    (
        "core::auth::session_settings::UNREMEMBERED_HOURS",
        "from which to which number a setting goes; `docs/auth-security.md` states both",
    ),
    (
        "core::presentation::blocks::MAX_LENGTH",
        "an option of a text box that the project sets, no number",
    ),
    (
        "core::presentation::blocks::MOST_CHOICES",
        "an option of a list that the project sets, no number",
    ),
    (
        "services::auth::engine::FLOW_SECONDS",
        "another name of `services::auth::providers::flow::FLOW_SECONDS`, which is on the page",
    ),
    (
        "services::auth::twofactor::totp::STEP_SECS",
        "how long one code of an authenticator app is shown, as RFC 6238 has it for every app",
    ),
    (
        "services::files::serve::SNIFF_MOST",
        "how much of a file is read to tell its type; a file is not refused by it",
    ),
    (
        "services::files::storage::MOST_KEY",
        "the name of a stored file, which Headla makes itself",
    ),
    (
        "services::items::revisions::schedules::MOST_DUE",
        "how many scheduled changes one run of the job takes; the rest wait for the next minute",
    ),
];

/// The words that say that a constant is a limit: a largest number, or a time.
const WORDS: [&str; 14] = [
    "MAX", "MOST", "LONGEST", "LARGEST", "LIMIT", "TIMEOUT", "WAIT", "TTL", "MS", "SECS",
    "SECONDS", "MINUTES", "HOURS", "DAYS",
];

/// Does the name of a constant say that it is a limit?
fn is_limit_name(name: &str) -> bool {
    name.split('_').any(|word| WORDS.contains(&word))
}

/// The name of the constant `name` of the file at `path`, or None for a file outside a `src` folder.
fn id(path: &str, name: &str) -> Option<String> {
    let (home, file) = path.strip_suffix(".rs")?.split_once("/src/")?;
    let home = home.strip_prefix("crates/").unwrap_or(home);
    let parts = file.split('/').filter(|p| !matches!(*p, "mod" | "lib"));
    let place: Vec<&str> = [home].into_iter().chain(parts).collect();
    Some(format!("{}::{name}", place.join("::")))
}

/// The number `n` of the constant `name`, in seconds when its name ends in a unit of time (`ACCESS_TOKEN_TTL_MS`, `RESET_MINUTES`). None for
/// milliseconds that are no whole seconds.
fn in_seconds(name: &str, n: u64) -> Option<u64> {
    match name.rsplit('_').next() {
        Some("MS") => n.is_multiple_of(1000).then_some(n / 1000),
        Some("MINUTES") => n.checked_mul(60),
        Some("HOURS") => n.checked_mul(3600),
        Some("DAYS") => n.checked_mul(24 * 3600),
        _ => Some(n),
    }
}

/// The number `text` gives: whole numbers, multiplied or shifted, also as the seconds of a `Duration`.
fn number(text: &str) -> Option<u64> {
    let text = text.trim();
    let seconds = text.strip_prefix("Duration::from_secs(");
    let text = seconds.map_or(Some(text), |s| s.strip_suffix(')'))?;
    if let Some((left, right)) = text.split_once("<<") {
        return number(left)?.checked_shl(u32::try_from(number(right)?).ok()?);
    }
    text.split('*')
        .map(|part| part.trim().replace('_', "").parse::<u64>().ok())
        .try_fold(1u64, |all, part| all.checked_mul(part?))
}

/// The constants that `code` declares: (name, constant).
fn declared(code: &str) -> Vec<(&str, Constant)> {
    let mut found = vec![];
    for (at, word) in code.match_indices("const ") {
        let before = code[..at].rsplit('\n').next().unwrap_or_default().trim();
        if !(before.is_empty() || before == "pub" || before.starts_with("pub(")) {
            continue;
        }
        let statement = code[at + word.len()..].split(';').next();
        let Some((name, rest)) = statement.and_then(|s| s.split_once(':')) else {
            continue;
        };
        // `const fn made() … let x: …` is a function.
        if name.contains(' ') {
            continue;
        }
        let value = rest.split_once('=').and_then(|(_, text)| number(text));
        let value = value.and_then(|n| in_seconds(name, n));
        let public = before == "pub";
        found.push((name, Constant { public, value }));
    }
    found
}

/// Every constant of the product code in `sources`, (path, text) of the Rust files of the tree. Tests do not count.
pub fn constants(sources: &[(String, String)]) -> BTreeMap<String, Constant> {
    let tests = test_only(sources);
    let mut all: BTreeMap<String, Constant> = BTreeMap::new();
    for (path, text) in sources.iter().filter(|(p, _)| scanned(p, &tests, &[])) {
        let code = without_rust_comments(&production(text));
        for (name, constant) in declared(&code) {
            let Some(id) = id(path, name) else {
                continue;
            };
            let known = all.entry(id).or_insert(constant);
            if *known != constant {
                *known = Constant {
                    public: known.public || constant.public,
                    value: None,
                };
            }
        }
    }
    all
}
