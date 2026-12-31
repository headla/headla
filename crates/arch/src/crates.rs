//! Crate rules: the workspace crates one crate depends on, read from its `Cargo.toml`, are the
//! edges of the allowed table (ARCHITECTURE.md, "Crates"). Dependencies point inward:
//! `server -> api -> services -> access, db, cache, events, jobs, mail, secrets, net -> core`. Any crate may use
//! `registry-build` in its build script, and any test or build section may use `testkit` and `testroot`,
//! except in the standalone crates, which use no Headla crate at all.

use crate::dependency_lines::{dependencies, inherits, quoted, Dependency};
use std::collections::BTreeMap;

/// What each crate may depend on. A crate that is not in the table is an offender until it is added.
/// `arch` may read anything and nothing depends on it, so it is not listed. A new crate is a new row.
const ALLOWED: &[(&str, &[&str])] = &[
    ("core", &[]),
    ("events", &["core"]),
    ("registry-build", &[]),
    ("testroot", &[]),
    ("access", &["core"]),
    ("cache", &["core"]),
    ("secrets", &["core"]),
    ("net", &["core"]),
    ("wire", &["core"]),
    ("jobs", &["core", "events"]),
    ("mail", &["core", "jobs", "secrets"]),
    ("db", &["core"]),
    (
        "services",
        &[
            "core", "access", "db", "cache", "events", "jobs", "mail", "secrets", "net",
        ],
    ),
    ("api", &["core", "services", "wire"]),
    (
        "server",
        &[
            "core", "api", "services", "access", "db", "cache", "events", "jobs", "mail",
            "secrets", "net", "wire",
        ],
    ),
    ("check", &["server", "testkit", "testroot"]),
    (
        "testkit",
        &[
            "core", "access", "db", "cache", "events", "jobs", "mail", "secrets", "services", "net",
        ],
    ),
    ("admin", &["core", "wire"]),
];

/// Crates that stand alone (issue #285, ARCHITECTURE.md "Standalone crates"): no dependency on any other
/// Headla crate in any section, the test and build helpers included, so each can later be published by itself.
pub const STANDALONE: &[&str] = &["registry-build", "testroot"];

/// Crates exempt from the table.
const FREE: &[&str] = &["arch"];

/// Every crate the table knows, the free ones included (the crate table of ARCHITECTURE.md lists them).
pub fn known_crates() -> Vec<&'static str> {
    ALLOWED
        .iter()
        .map(|(name, _)| *name)
        .chain(FREE.iter().copied())
        .collect()
}

/// Which section of a manifest a dependency sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Normal,
    Dev,
    Build,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Normal => "",
            Kind::Dev => " (dev)",
            Kind::Build => " (build)",
        }
    }
}

/// The section kind of a dependency table: its last part (`target.'cfg(unix)'.dev-dependencies` is `Dev`).
fn kind_of(table: &str) -> Option<Kind> {
    match table.rsplit('.').next().unwrap_or(table) {
        "dependencies" => Some(Kind::Normal),
        "dev-dependencies" => Some(Kind::Dev),
        "build-dependencies" => Some(Kind::Build),
        _ => None,
    }
}

/// The workspace crate a dependency key names: `headla-db` is `db`, `headla` is `server`.
fn crate_of(key: &str) -> Option<String> {
    match key {
        "headla" => Some("server".into()),
        k => k.strip_prefix("headla-").map(str::to_string),
    }
}

/// The workspace crate one dependency line names: by `package = "headla-x"`, by a `path` that ends in a crate
/// folder, or by its key.
fn crate_named(line: &str, key: &str) -> Option<String> {
    if let Some(name) = quoted(line, "package").and_then(crate_of) {
        return Some(name);
    }
    let folder = quoted(line, "path").and_then(|p| p.trim_end_matches('/').rsplit('/').next());
    if let Some(folder) = folder {
        if known_crates().contains(&folder) {
            return Some(folder.to_string());
        }
    }
    crate_of(key)
}

/// The workspace manifest's path among the manifests a rule is given; it is read, never checked.
const WORKSPACE: &str = "Cargo.toml";

/// The keys of the workspace manifest's `[workspace.dependencies]` that name a workspace crate, so an
/// inherited `base.workspace = true` resolves to the crate the workspace renamed (`base = { package = "headla-core" }`).
fn workspace_keys(root: &str) -> BTreeMap<String, String> {
    dependencies(root)
        .into_iter()
        .filter(|d| d.table == "workspace.dependencies")
        .filter_map(|d| crate_named(&d.line, &d.key).map(|name| (d.key, name)))
        .collect()
}

/// The workspace crate one dependency names, through the workspace manifest when the line inherits.
fn crate_of_dependency(dep: &Dependency, workspace: &BTreeMap<String, String>) -> Option<String> {
    let inherited = inherits(&dep.line)
        .then(|| workspace.get(&dep.key))
        .flatten();
    inherited
        .cloned()
        .or_else(|| crate_named(&dep.line, &dep.key))
}

/// The crate a manifest path belongs to: `crates/db/Cargo.toml` is `db`, `admin/Cargo.toml` is `admin`.
fn owner(path: &str) -> String {
    match path.split('/').collect::<Vec<_>>().as_slice() {
        ["crates", name, _] => (*name).to_string(),
        [name, _] => (*name).to_string(),
        _ => path.to_string(),
    }
}

/// The workspace edges of one manifest: (target crate, kind).
fn edges(text: &str, workspace: &BTreeMap<String, String>) -> Vec<(String, Kind)> {
    dependencies(text)
        .iter()
        .filter(|d| !d.table.starts_with("workspace"))
        .filter_map(|d| Some((crate_of_dependency(d, workspace)?, kind_of(&d.table)?)))
        .collect()
}

fn allowed(from: &str, to: &str, kind: Kind) -> bool {
    if FREE.contains(&from) {
        return true;
    }
    if STANDALONE.contains(&from) {
        return false;
    }
    let table = ALLOWED.iter().find(|(name, _)| *name == from);
    match table {
        None => false,
        Some((_, targets)) => {
            targets.contains(&to)
                || (kind != Kind::Normal && to == "testkit")
                || (kind == Kind::Build && to == "registry-build")
                || (kind != Kind::Normal && to == "testroot")
        }
    }
}

/// Edges that are not in the table, as `from -> to` (with `(dev)` or `(build)` for those sections).
/// A crate missing from the table is reported as `from -> ?`.
/// A manifest at the path `Cargo.toml` is the workspace manifest: it resolves the inherited keys and is not checked.
pub fn offenders(manifests: &[(String, String)]) -> Vec<String> {
    let workspace = manifests
        .iter()
        .find(|(path, _)| path == WORKSPACE)
        .map(|(_, text)| workspace_keys(text))
        .unwrap_or_default();
    let mut out = vec![];
    for (path, text) in manifests.iter().filter(|(path, _)| path != WORKSPACE) {
        let from = owner(path);
        if !FREE.contains(&from.as_str()) && !ALLOWED.iter().any(|(n, _)| *n == from) {
            out.push(format!("{from} -> ?"));
        }
        for (to, kind) in edges(text, &workspace) {
            if !allowed(&from, &to, kind) {
                out.push(format!("{from} -> {to}{}", kind.label()));
            }
        }
    }
    out
}

/// What a standalone crate lacks of "its own docs, examples and tests" (ARCHITECTURE.md, "Standalone crates"): a
/// `README.md`, a program in `examples/` and a `#[test]` outside `examples/`, read from the files of the tree as
/// (path, text). Each gap reads `name: no ...`.
pub fn standalone_gaps(files: &[(String, String)]) -> Vec<String> {
    type Want = fn(&str, &str) -> bool;
    let wants: [(&str, Want); 3] = [
        ("README.md", |p, _| p == "README.md"),
        ("example in examples/", |p, _| {
            p.starts_with("examples/") && p.ends_with(".rs")
        }),
        ("test", |p, t| {
            p.ends_with(".rs") && !p.starts_with("examples/") && t.contains("#[test]")
        }),
    ];
    let mut out = vec![];
    for name in STANDALONE {
        let dir = format!("crates/{name}/");
        let mine: Vec<(&str, &str)> = files
            .iter()
            .filter_map(|(p, t)| Some((p.strip_prefix(&dir)?, t.as_str())))
            .collect();
        for (what, want) in wants {
            if !mine.iter().any(|(p, t)| want(p, t)) {
                out.push(format!("{name}: no {what}"));
            }
        }
    }
    out
}
