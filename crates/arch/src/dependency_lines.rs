//! The dependency lines of a Cargo manifest, read the way the crate rule needs them (issue #285): comments
//! removed, a dotted section `[dependencies.x]` joined into one `x = { ... }` line, and the table each line
//! sits in. A line that inherits from the workspace (`x.workspace = true`) is told apart, so the rule can
//! look its key up in the workspace manifest.

/// One dependency of a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The table it sits in: `dependencies`, `target.'cfg(unix)'.dev-dependencies`, `workspace.dependencies`.
    pub table: String,
    /// Its key: `base` of `base = { package = "headla-core" }`.
    pub key: String,
    /// The whole line, without its comment; a dotted section is joined into `key = { field, field }`.
    pub line: String,
}

const TABLES: &[&str] = &["dependencies", "dev-dependencies", "build-dependencies"];

/// Whether a section name is a dependency table (its last part is one of [`TABLES`]).
pub fn is_table(name: &str) -> bool {
    TABLES.contains(&name.rsplit('.').next().unwrap_or(name))
}

/// A line without its comment: the text from the first `#` outside a quoted string on is dropped.
pub fn uncommented(line: &str) -> &str {
    let (mut quote, mut escaped) = (None, false);
    for (at, c) in line.char_indices() {
        match (quote, c) {
            (None, '#') => return &line[..at],
            (None, '"' | '\'') => quote = Some(c),
            (Some('"'), '\\') => {
                escaped = !escaped;
                continue;
            }
            (Some(q), c) if c == q && !escaped => quote = None,
            _ => {}
        }
        escaped = false;
    }
    line
}

fn unquoted(key: &str) -> String {
    key.trim().trim_matches(['"', '\'']).to_string()
}

/// The key of a dependency line: `headla-db` of `headla-db.workspace = true` or of `"headla-db" = { ... }`.
pub fn key_of(line: &str) -> String {
    unquoted(line.split(['=', '.', ' ']).next().unwrap_or_default())
}

/// The quoted value of `field = "..."` (or `'...'`) in a dependency line, with any spaces around `=`.
/// The field must be a whole key: `path` does not match inside `xpath`.
pub fn quoted<'a>(line: &'a str, field: &str) -> Option<&'a str> {
    line.match_indices(field).find_map(|(at, _)| {
        let before = line[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_') {
            return None;
        }
        let rest = line[at + field.len()..].trim_start().strip_prefix('=')?;
        let rest = rest.trim_start();
        let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        rest[1..].split(quote).next()
    })
}

/// Whether a line takes its dependency from the workspace manifest: `x.workspace = true` or
/// `x = { workspace = true, ... }`.
pub fn inherits(line: &str) -> bool {
    let tight: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    [".workspace=true", "{workspace=true", ",workspace=true"]
        .iter()
        .any(|form| tight.contains(form))
}

fn joined((table, key, fields): (String, String, Vec<String>)) -> Dependency {
    let line = format!("{key} = {{ {} }}", fields.join(", "));
    Dependency { table, key, line }
}

/// Every dependency of a manifest, in the order of the text.
pub fn dependencies(text: &str) -> Vec<Dependency> {
    let mut out = vec![];
    let mut table: Option<String> = None;
    let mut dotted: Option<(String, String, Vec<String>)> = None;
    for line in text.lines().map(|l| uncommented(l).trim()) {
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[') {
            out.extend(dotted.take().map(joined));
            let name = name.trim_end_matches(']').trim();
            table = is_table(name).then(|| name.to_string());
            if table.is_none() {
                dotted = name
                    .rsplit_once('.')
                    .filter(|(head, _)| is_table(head))
                    .map(|(head, key)| (head.to_string(), unquoted(key), vec![]));
            }
        } else if let Some((_, _, fields)) = dotted.as_mut() {
            fields.push(line.to_string());
        } else if let Some(table) = &table {
            let (key, line) = (key_of(line), line.to_string());
            out.push(Dependency {
                table: table.clone(),
                key,
                line,
            });
        }
    }
    out.extend(dotted.map(joined));
    out
}
