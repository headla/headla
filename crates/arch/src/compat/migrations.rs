//! Migrations only add. A migration that drops or renames a table or a column, or changes the type of a column, breaks the
//! people who read that column or keep data in it, so it is refused, with two ways through: a rename that keeps the old name
//! working in the same file (a view with the old table name, a generated column with the old column name: the alias period
//! that renaming keys already uses), and a line `-- headla:breaking <version>` in a migration that belongs to a later major
//! version than the last release, which says on purpose that this migration breaks.

use super::policy::major;

/// The words of the SQL (lower case, quotes and comments and strings left out) and its `;`.
fn tokens(sql: &str) -> Vec<String> {
    let chars: Vec<char> = sql.chars().collect();
    let (mut out, mut word, mut i) = (vec![], String::new(), 0);
    let flush = |word: &mut String, out: &mut Vec<String>| {
        if !word.is_empty() {
            out.push(std::mem::take(word));
        }
    };
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '-' && next == Some('-') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 1;
        } else if c == '\'' {
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                i += 1;
            }
            flush(&mut word, &mut out);
        } else if c.is_alphanumeric() || c == '_' || c == '.' {
            word.extend(c.to_lowercase());
        } else if c == '"' {
            // The quotes of a name are not part of it.
        } else {
            flush(&mut word, &mut out);
            if c == ';' {
                out.push(";".into());
            }
        }
        i += 1;
    }
    flush(&mut word, &mut out);
    out
}

/// What a migration does that breaks, and whether it keeps the old name working at once.
#[derive(Debug, PartialEq, Eq)]
pub struct Destructive {
    pub what: String,
    pub aliased: bool,
}

fn at(t: &[String], i: usize, words: &[&str]) -> bool {
    words
        .iter()
        .enumerate()
        .all(|(k, w)| t.get(i + k).is_some_and(|x| x == w))
}

/// The index after the optional words (`if exists`, `only`) that may follow `from`.
fn skip(t: &[String], mut i: usize) -> usize {
    while t
        .get(i)
        .is_some_and(|w| matches!(w.as_str(), "if" | "exists" | "only"))
    {
        i += 1;
    }
    i
}

fn has_view(t: &[String], name: &str) -> bool {
    (0..t.len()).any(|i| {
        let j = if at(t, i, &["create", "or", "replace", "view"]) {
            i + 4
        } else if at(t, i, &["create", "view"]) {
            i + 2
        } else {
            return false;
        };
        t.get(j).is_some_and(|n| n == name)
    })
}

/// Does the file add the column `name` as one computed from another (the old name of a renamed column keeps answering)?
fn has_generated(t: &[String], name: &str) -> bool {
    (0..t.len()).any(|i| {
        at(t, i, &["add", "column"]) && {
            let j = skip(t, i + 2);
            let rest = t[j..].iter().take_while(|w| *w != ";");
            t.get(j).is_some_and(|n| n == name) && rest.clone().any(|w| w == "generated")
        }
    })
}

/// The statements of one migration that break a client.
pub fn destructive(sql: &str) -> Vec<Destructive> {
    let t = tokens(sql);
    let mut out = vec![];
    let mut table = String::new();
    for i in 0..t.len() {
        if at(&t, i, &["alter", "table"]) {
            table = t.get(skip(&t, i + 2)).cloned().unwrap_or_default();
        }
        let named = |from: usize| t.get(skip(&t, from)).cloned().unwrap_or_default();
        let mut push = |what: String, aliased: bool| out.push(Destructive { what, aliased });
        if at(&t, i, &["drop", "table"]) {
            push(format!("drops the table {}", named(i + 2)), false);
        } else if at(&t, i, &["drop", "column"]) {
            push(
                format!("drops the column {} of {table}", named(i + 2)),
                false,
            );
        } else if at(&t, i, &["drop", "schema"]) {
            push(format!("drops the schema {}", named(i + 2)), false);
        } else if at(&t, i, &["rename", "column"]) {
            let old = named(i + 2);
            let aliased = has_generated(&t, &old);
            push(format!("renames the column {old} of {table}"), aliased);
        } else if at(&t, i, &["rename", "to"]) && is_table_rename(&t, i) {
            push(format!("renames the table {table}"), has_view(&t, &table));
        } else if at(&t, i, &["alter", "column"]) && column_type_changes(&t, i) {
            push(
                format!("changes the type of the column {}", named(i + 2)),
                false,
            );
        }
    }
    out
}

/// Is the `rename to` at `i` the rename of the table of the statement (`alter table t rename to u`)?
fn is_table_rename(t: &[String], i: usize) -> bool {
    let start = (0..i).rev().find(|k| t[*k] == ";").map_or(0, |k| k + 1);
    at(t, start, &["alter", "table"]) && skip(t, start + 2) + 1 == i
}

fn column_type_changes(t: &[String], i: usize) -> bool {
    let j = skip(t, i + 2) + 1;
    at(t, j, &["type"]) || at(t, j, &["set", "data", "type"])
}

/// The version after `-- headla:breaking` in the migration, if it says so.
pub fn marker(sql: &str) -> Option<String> {
    sql.lines()
        .filter_map(|l| l.trim().strip_prefix("--"))
        .filter_map(|l| l.trim().strip_prefix("headla:breaking"))
        .map(|v| v.trim().to_string())
        .next()
}

/// The number a migration file starts with: "0014" for "migrations/0014_account_lock.sql".
fn number_of(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split('_').next().unwrap_or(name)
}

/// Every number that two migration files share: two branches that each add a migration can pick the same number,
/// and the merged tree then cannot set up a database.
fn numbers_used_twice(files: &[(String, String)]) -> Vec<String> {
    let mut numbers: Vec<&str> = files.iter().map(|(p, _)| number_of(p)).collect();
    numbers.sort_unstable();
    let mut twice: Vec<&str> = numbers
        .windows(2)
        .filter(|w| w[0] == w[1])
        .map(|w| w[0])
        .collect();
    twice.dedup();
    twice
        .into_iter()
        .map(|n| {
            format!(
                "migration number {n} is used twice: name the newer file by the time it was made"
            )
        })
        .collect()
}

/// What is wrong with the migrations `(file name, text)`: a number that two files share, and every statement that breaks,
/// unless it keeps the old name working or the migration says on purpose that it breaks in a major version after the last
/// release `release`.
pub fn problems(files: &[(String, String)], release: &str, now: &str) -> Vec<String> {
    let mut out = numbers_used_twice(files);
    for (name, sql) in files {
        let allowed =
            marker(sql).is_some_and(|v| major(&v) > major(release) && major(now) >= major(&v));
        for d in destructive(sql)
            .into_iter()
            .filter(|d| !d.aliased && !allowed)
        {
            out.push(format!(
                "{name} {}. A migration only adds: add the new table or column, keep the old one working, and remove it in a major version \
                 (a line `-- headla:breaking <version>` says that on purpose)",
                d.what
            ));
        }
        if let Some(v) = marker(sql).filter(|v| major(v) <= major(release)) {
            out.push(format!("{name}: `-- headla:breaking {v}` names a version that is not after the last release {release}"));
        }
    }
    out
}

/// The first migration: the only one until the first release (issue #420), and never edited after it.
pub const INITIAL: &str = "0001_initial.sql";

/// True until the first release (issue #420): [`INITIAL`] was the only migration file and was edited in place. Since the release every
/// new migration is a new file named by the time it was made (issue #297).
pub const ONE_FILE: bool = false;

/// Is `name` the name of a migration made at a time, `<YYYYMMDDhhmmss>_<name>.sql` (`20261205173000_add_tags.sql`), with a
/// real month, day, hour, minute and second and a lower-case name? `sqlx` reads the time as the version, so files run in the
/// order they were made, and two branches never pick the same one.
fn timed(name: &str) -> bool {
    let Some((time, rest)) = name.split_once('_') else {
        return false;
    };
    let part = |from: usize, to: usize| time.get(from..to).and_then(|p| p.parse::<u32>().ok());
    let dated = time.len() == 14
        && time.bytes().all(|b| b.is_ascii_digit())
        && part(4, 6).is_some_and(|m| (1..=12).contains(&m))
        && part(6, 8).is_some_and(|d| (1..=31).contains(&d))
        && part(8, 10).is_some_and(|h| h < 24)
        && part(10, 12).is_some_and(|m| m < 60)
        && part(12, 14).is_some_and(|s| s < 60);
    let label = rest.strip_suffix(".sql").unwrap_or_default();
    dated
        && label.starts_with(|c: char| c.is_ascii_lowercase())
        && label
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// What is wrong with the names of the files in `migrations/`. While `one_file` (see [`ONE_FILE`]) it is every file but
/// [`INITIAL`] (issue #420); after it, every new file that is not named by its time (issue #297). The files that have a
/// number keep it.
pub fn names_problems(names: &[String], one_file: bool) -> Vec<String> {
    names
        .iter()
        .filter(|name| name.as_str() != INITIAL)
        .filter(|name| one_file || !timed(name))
        .map(|name| {
            if one_file {
                format!(
                    "migrations/{name} is a second migration file: edit migrations/{INITIAL} in place until the first \
                     release, then reset the development database"
                )
            } else {
                format!(
                    "migrations/{name}: name a new migration by the time it was made, `<YYYYMMDDhhmmss>_<name>.sql` \
                     (for example 20261205173000_name.sql), so two branches never pick the same name"
                )
            }
        })
        .collect()
}
