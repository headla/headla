//! The environment variables the configuration reads (issue #1380), for the tests that hold the table of `docs/install.md`
//! and the names in `docs/security/operating.md` (issue #1511) to them.
//!
//! The configuration (`crates/server/src/config`) reads a variable in one of three ways: `var("NAME")`, `secret("NAME")` for one that
//! holds a secret (it then has the form `NAME_FILE` too, issue #1502), or by handing both to a registry that asks for the variables its
//! entries name ([`REGISTRIES`]), where `secret(NAME, …)` declares a secret. Any other way would hide a name from this rule, so it is reported.

use crate::comments::{rust_strings, without_rust_comments};
use crate::gated_code::{production, scanned, test_only};
use crate::layers::CONFIG_HOME;
use std::collections::BTreeSet;

/// The calls that hand `var` to a registry, and where that registry names its variables.
pub const REGISTRIES: &[(&str, &[&str])] = &[
    (
        "Settings::collect(",
        &["crates/services/src/activity/export/sinks/"],
    ),
    (
        "StorageChoice::collect(",
        &[
            "crates/services/src/files/choice.rs",
            "crates/services/src/files/drivers/",
        ],
    ),
];

/// The file with the one function that reads a variable by any name.
const READER: &str = "crates/server/src/config/vars/mod.rs";

/// What the configuration reads.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Read {
    /// The names of the variables, the `_FILE` form of each secret included.
    pub names: BTreeSet<String>,
    /// The names of the variables that are marked as a secret.
    pub secrets: BTreeSet<String>,
    /// `path: code` of every read whose name this rule cannot see.
    pub hidden: Vec<String>,
}

/// A use of the word `var`.
enum Use {
    /// The variable of this name is read.
    Name(String),
    /// The definition, an import, a shorter path to it under the same name, or a registry that is given `var`.
    Plain,
    /// The name of the variable is not written here.
    Hidden,
}

/// Does the statement that ends with this `var` call it `var` too: `use super::var;` or `let var = vars::var;`? Under another name
/// (`let read = vars::var;`) the reads that follow would not be seen.
fn keeps_the_name(before: &str) -> bool {
    let statement = before.rsplit([';', '{', '}']).next().unwrap_or_default();
    let statement = statement.trim_start();
    let import = statement.starts_with("use ")
        || (statement.starts_with("pub") && statement.contains(" use "));
    import || statement.starts_with("let var = ")
}

/// What the `var` between `before` and `after` does.
fn judge(before: &str, after: &str) -> Use {
    if let Some(argument) = after.strip_prefix('(') {
        if before.ends_with("fn ") {
            return Use::Plain;
        }
        let name = argument.trim_start().strip_prefix('"');
        return match name.and_then(|a| a.split_once('"')) {
            Some((name, _)) => Use::Name(name.to_string()),
            None => Use::Hidden,
        };
    }
    let known = REGISTRIES.iter().any(|(call, _)| {
        // The whole path of the call: `MailSettings::collect(` and `mail::Settings::collect(` belong to registries this rule does not know.
        let path = before.strip_suffix(call);
        path.is_some_and(|b| !b.ends_with(|c| in_a_name(c) || c == ':'))
    });
    let still_var = after.starts_with(';') && keeps_the_name(before);
    if known || before.ends_with("let ") || still_var {
        Use::Plain
    } else {
        Use::Hidden
    }
}

/// Is `c` part of a name?
fn in_a_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Every use of a word that starts with `var` in `code`: the text before it, and the text after the word `var`.
fn uses(code: &str) -> impl Iterator<Item = (&str, &str)> {
    code.match_indices("var")
        .map(|(at, word)| (&code[..at], &code[at + word.len()..]))
        .filter(|(before, _)| !before.ends_with(in_a_name))
}

/// Is the word `var` + the start of `after` one of the other readers of the standard library: `var_os`, `vars_os` or a called `vars()`?
/// The module of that name (`vars::files`) is none.
fn other_reader(after: &str) -> bool {
    let (rest, tail) = after.split_at(after.find(|c| !in_a_name(c)).unwrap_or(after.len()));
    matches!(rest, "_os" | "s_os") || (rest == "s" && tail.starts_with('('))
}

/// Is this the one read of [`READER`] that takes any name: `std::env::var(name)`?
fn the_reader(before: &str, after: &str) -> bool {
    before.ends_with("std::env::") && after.starts_with("(name)")
}

/// The secrets that `code` reads or declares: the first argument of each call of `secret`, a name or a constant of the same file. What
/// cannot be read so is in the second list.
fn secrets_in(code: &str) -> (Vec<String>, Vec<String>) {
    let (mut names, mut hidden) = (vec![], vec![]);
    for (at, call) in code.match_indices("secret(") {
        let before = &code[..at];
        if before.ends_with("fn ") || before.ends_with(in_a_name) {
            continue;
        }
        let argument = code[at + call.len()..].split([',', ')']).next();
        let argument = argument.unwrap_or_default().trim();
        let value = code
            .split_once(&format!("const {argument}: &str = "))
            .map_or(argument, |(_, value)| value);
        match value.strip_prefix('"').and_then(|v| v.split_once('"')) {
            Some((name, _)) => names.push(name.to_string()),
            None => hidden.push(format!("secret({argument}")),
        }
    }
    (names, hidden)
}

/// Add the secrets of one file.
fn read_secrets(path: &str, code: &str, read: &mut Read) {
    let (names, hidden) = secrets_in(code);
    let hidden = hidden.into_iter().map(|call| format!("{path}: {call}"));
    read.hidden.extend(hidden);
    for name in names {
        read.names.insert(format!("{name}_FILE"));
        read.names.insert(name.clone());
        read.secrets.insert(name);
    }
}

/// The words in the name of a variable that holds a secret.
const SECRET_WORDS: &[&str] = &["SECRET", "PASSWORD", "KEY", "TOKEN", "CREDENTIALS"];

/// The variables with such a word that hold no secret: `HEADLA_TLS_KEY` is the path of the key file.
const NO_SECRET: &[&str] = &["HEADLA_TLS_KEY"];

/// The variables of `read` that are named like a secret and not marked as one.
pub fn unmarked(read: &Read) -> Vec<&String> {
    let by_file = |name: &str| {
        name.strip_suffix("_FILE")
            .is_some_and(|n| read.secrets.contains(n))
    };
    let names = read.names.iter().filter(|n| {
        n.split('_').any(|word| SECRET_WORDS.contains(&word))
            && !NO_SECRET.contains(&n.as_str())
            && !read.secrets.contains(*n)
            && !by_file(n)
    });
    names.collect()
}

/// Add what one file of the configuration reads.
fn read_file(path: &str, code: &str, read: &mut Read) {
    for (before, after) in uses(code) {
        let used = if !after.starts_with(in_a_name) {
            judge(before, after)
        } else if other_reader(after) {
            Use::Hidden
        } else {
            Use::Plain
        };
        match used {
            Use::Name(name) => {
                read.names.insert(name);
            }
            Use::Hidden if !(path == READER && the_reader(before, after)) => {
                let line = before.lines().next_back().unwrap_or_default().trim_start();
                let rest = after.lines().next().unwrap_or_default();
                read.hidden.push(format!("{path}: {line}var{rest}"));
            }
            _ => {}
        }
    }
}

/// Is `text` written like the name of an environment variable (`HEADLA_FILES_DIR`)?
fn is_variable_name(text: &str) -> bool {
    text.contains('_')
        && text.starts_with(|c: char| c.is_ascii_uppercase())
        && text
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// What the configuration in `sources` reads: (path, text) of the Rust files of the tree. Tests and comments do not count.
pub fn read_by_the_configuration(sources: &[(String, String)]) -> Read {
    let tests = test_only(sources);
    let mut read = Read::default();
    for (path, text) in sources.iter().filter(|(p, _)| scanned(p, &tests, &[])) {
        let of_a_registry = REGISTRIES
            .iter()
            .flat_map(|(_, places)| places.iter())
            .any(|place| path.starts_with(place));
        if path.starts_with(CONFIG_HOME) {
            let code = without_rust_comments(&production(text));
            read_file(path, &code, &mut read);
            read_secrets(path, &code, &mut read);
        } else if of_a_registry {
            let code = production(text);
            // `env!("OUT_DIR")` is read when Headla is built, not when it runs.
            let names = rust_strings(&code)
                .into_iter()
                .filter(|(_, s)| !code.contains(&format!("env!({s})")))
                .map(|(_, s)| s.trim_matches('"'))
                .filter(|s| is_variable_name(s));
            read.names.extend(names.map(String::from));
            read_secrets(path, &without_rust_comments(&code), &mut read);
        }
    }
    read
}

/// Every name of a variable that stands anywhere in the Markdown `text`, commands included.
pub fn variables_in(text: &str) -> BTreeSet<String> {
    text.split(|c| !in_a_name(c))
        .filter(|word| is_variable_name(word))
        .map(String::from)
        .collect()
}
