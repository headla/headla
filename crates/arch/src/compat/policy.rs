//! How a breaking change is let through: only in a major version, by name, and (where it can be announced) after it was
//! announced. Everything else is a problem the build reports.

/// One change that breaks a client of the last release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breaking {
    /// What changed, in words that name the route, the field or the column: this is the line that is listed to let it through.
    pub what: String,
    /// Was it announced in the last release (the route or field marked `deprecated`, the `Deprecation` and `Sunset` headers
    /// described)? `None` when the change cannot be marked in advance (a field that becomes required).
    pub announced: Option<bool>,
}

impl Breaking {
    pub fn new(what: impl Into<String>, announced: Option<bool>) -> Breaking {
        Breaking {
            what: what.into(),
            announced,
        }
    }
}

/// The major version of `1.4.2` (0 when the text is not a version).
pub fn major(version: &str) -> u64 {
    version
        .trim()
        .split('.')
        .next()
        .and_then(|m| m.parse().ok())
        .unwrap_or(0)
}

/// The lines of a list of allowed breaking changes: comments (`#`) and blank lines left out.
pub fn listed(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

/// What is wrong with the breaking changes `found` when `allowed` is the list of changes let through, `release` the
/// version of the last release and `now` the version of this branch. Empty when every change is let through.
pub fn problems(found: &[Breaking], allowed: &[String], release: &str, now: &str) -> Vec<String> {
    let mut out = vec![];
    let major_bump = major(now) > major(release);
    for b in found {
        let listed = allowed.contains(&b.what);
        if !listed {
            out.push(format!(
                "breaking change: {}. A change only adds. If it is deliberate, it belongs in a major version, listed in release/breaking.txt",
                b.what
            ));
        } else if !major_bump {
            out.push(format!(
                "breaking change: {} is listed, but this is version {now} and the last release is {release}: breaking changes wait for a major version",
                b.what
            ));
        } else if b.announced == Some(false) {
            out.push(format!(
                "breaking change: {} was not announced in {release}: mark it deprecated with the Deprecation and Sunset headers in a release first",
                b.what
            ));
        }
    }
    for a in allowed {
        if !found.iter().any(|b| b.what == *a) {
            out.push(format!(
                "release/breaking.txt lists \"{a}\", which is not a breaking change (any more): remove the line"
            ));
        }
    }
    out
}
