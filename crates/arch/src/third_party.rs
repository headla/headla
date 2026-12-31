//! Third-party files and their licences (issue #9). Headla ships files it did not write: fonts, the icon set,
//! the self-test's vendored script and the password lists. Each one keeps its licence only if the licence text
//! travels with it and `NOTICE` says where it came from. The rules here fail when a bundled third-party file is
//! not named in `NOTICE` by its path, when its folder holds no licence file that `NOTICE` names, or when `NOTICE`
//! names a file or folder that no longer exists. A second rule keeps the licences the release's third-party list accepts
//! (`about.toml`, read by cargo-about) the same as the ones `cargo deny check licenses` allows (`deny.toml`).

/// The extensions of font files: a font is always a third-party file wherever it lies.
const FONTS: [&str; 4] = [".woff2", ".woff", ".ttf", ".otf"];

/// The folders that hold bundled third-party data besides fonts and `vendor/` folders.
const DATA_FOLDERS: [&str; 2] = ["admin/assets/lucide/", "crates/core/data/"];

/// The tops of the tree whose paths `NOTICE` may name.
const TREE_TOPS: [&str; 2] = ["admin/", "crates/"];

/// The folder of a path, with its trailing slash (`a/b/c.txt` gives `a/b/`).
fn folder(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..=at])
}

/// The last part of a path.
fn name(path: &str) -> &str {
    &path[folder(path).len()..]
}

/// A licence file: its name starts with LICENSE, LICENCE, COPYING or OFL, in any case.
pub fn is_licence(path: &str) -> bool {
    let upper = name(path).to_ascii_uppercase();
    ["LICENSE", "LICENCE", "COPYING", "OFL"]
        .iter()
        .any(|start| upper.starts_with(start))
}

/// Headla's own notes beside third-party files: a README or the record of a pinned version.
fn is_own_note(path: &str) -> bool {
    matches!(name(path), "README.md" | "VERSION")
}

/// A third-party file that Headla bundles: a font, a file in a `vendor/` folder or in a bundled data folder.
pub fn is_third_party(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let kind = FONTS.iter().any(|ext| lower.ends_with(ext))
        || path.starts_with("vendor/")
        || path.contains("/vendor/")
        || DATA_FOLDERS.iter().any(|dir| path.starts_with(dir));
    kind && !is_licence(path) && !is_own_note(path)
}

/// The words of `NOTICE` that are paths into the tree (`admin/…`, `crates/…`), without the punctuation around them.
fn notice_paths(notice: &str) -> Vec<&str> {
    notice
        .split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | ';'))
        .map(|word| word.trim_end_matches(['.', ':']))
        .filter(|word| TREE_TOPS.iter().any(|top| word.starts_with(top)))
        .collect()
}

/// The problems of the bundled third-party files against `NOTICE`, over every path of the tree.
pub fn asset_problems(paths: &[String], notice: &str) -> Vec<String> {
    let named = notice_paths(notice);
    let mut found = vec![];
    let mut folders: Vec<&str> = vec![];
    for path in paths.iter().filter(|p| is_third_party(p)) {
        if !named.contains(&path.as_str()) {
            found.push(format!(
                "{path}: a bundled third-party file that NOTICE does not name by its path"
            ));
        }
        if !folders.contains(&folder(path)) {
            folders.push(folder(path));
        }
    }
    for dir in folders {
        let licences = paths
            .iter()
            .filter(|p| folder(p) == dir && is_licence(p) && named.contains(&p.as_str()));
        if licences.count() == 0 {
            found.push(format!(
                "{dir}: holds third-party files but no licence file that NOTICE names"
            ));
        }
    }
    let exists = |named: &str| {
        let inside = format!("{}/", named.trim_end_matches('/'));
        paths
            .iter()
            .any(|real| real == named || real.starts_with(&inside))
    };
    for path in named.iter().filter(|p| !exists(p)) {
        found.push(format!("NOTICE: names {path}, which is not in the tree"));
    }
    found
}

/// The licences a list allows, and the licences each named crate may use on top of them.
#[derive(Debug, PartialEq)]
pub struct Allowed {
    pub everyone: Vec<String>,
    pub crates: Vec<(String, Vec<String>)>,
}

/// The quoted words between the first `[` and the next `]` of `text`, leaving out `#` comment lines.
fn quoted(text: &str) -> Vec<String> {
    let inner = text
        .find('[')
        .and_then(|open| {
            text[open + 1..]
                .find(']')
                .map(|close| &text[open + 1..open + 1 + close])
        })
        .unwrap_or_default();
    inner
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default())
        .flat_map(|line| line.split('"').skip(1).step_by(2))
        .map(str::to_string)
        .collect()
}

/// What `deny.toml` allows: the `allow` list of `[licenses]` and each `{ crate = …, allow = […] }` exception.
pub fn deny_allows(deny: &str) -> Allowed {
    let licenses = deny.find("[licenses]").map_or("", |at| &deny[at..]);
    let everyone = licenses
        .find("\nallow = [")
        .map_or(vec![], |at| quoted(&licenses[at..]));
    let crates = deny
        .lines()
        .filter_map(|line| {
            let name = line.split("crate = \"").nth(1)?.split('"').next()?;
            let list = line.find("allow = [").map(|at| quoted(&line[at..]))?;
            Some((name.to_string(), list))
        })
        .collect();
    Allowed { everyone, crates }
}

/// What `about.toml` accepts: the top `accepted` list and the `accepted` list of each `[crate]` section.
pub fn about_accepts(about: &str) -> Allowed {
    let mut allowed = Allowed {
        everyone: vec![],
        crates: vec![],
    };
    let (mut section, mut offset) = (None, 0);
    for line in about.split_inclusive('\n') {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|n| n.strip_suffix(']')) {
            section = Some(name.to_string());
        } else if trimmed.starts_with("accepted = [") {
            let list = quoted(&about[offset..]);
            match &section {
                None => allowed.everyone = list,
                Some(name) => allowed.crates.push((name.clone(), list)),
            }
        }
        offset += line.len();
    }
    allowed
}

/// The differences between the licences `cargo deny` allows and the ones the release's third-party list accepts.
pub fn licence_list_problems(deny: &str, about: &str) -> Vec<String> {
    let (deny, about) = (deny_allows(deny), about_accepts(about));
    let mut found = vec![];
    for licence in deny.everyone.iter().filter(|l| !about.everyone.contains(l)) {
        found.push(format!(
            "deny.toml allows {licence}, which about.toml does not accept"
        ));
    }
    for licence in about.everyone.iter().filter(|l| !deny.everyone.contains(l)) {
        found.push(format!(
            "about.toml accepts {licence}, which deny.toml does not allow"
        ));
    }
    for (name, list) in deny.crates.iter().filter(|c| !about.crates.contains(c)) {
        found.push(format!(
            "deny.toml lets {name} use {list:?}, which about.toml does not"
        ));
    }
    for (name, list) in about.crates.iter().filter(|c| !deny.crates.contains(c)) {
        found.push(format!(
            "about.toml lets {name} use {list:?}, which deny.toml does not"
        ));
    }
    found
}
