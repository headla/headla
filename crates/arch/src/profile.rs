//! Build-speed rule (issue #240): the dev and test profiles write only the line tables of the workspace's own crates (a backtrace keeps
//! file and line numbers) and no debug info for dependencies, with the debug info next to the object files (`split-debuginfo =
//! "unpacked"`), so a rebuild writes and links far less. The release profile sets no debug info.
//!
//! Size rule (issue #451): the release binary leaves out its symbol table (`strip = "symbols"`; a panic still names its file
//! and line), and the web admin is built for size with the profile `admin-wasm`, the one `crates/server/build.rs` names.

/// The `key = value` pairs of the section `[header]` of a manifest (values as written, quotes kept); None when there is no such section.
pub fn section(manifest: &str, header: &str) -> Option<Vec<(String, String)>> {
    let mut inside = false;
    let mut found = false;
    let mut pairs = vec![];
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == format!("[{header}]");
            found |= inside;
        } else if inside {
            if let Some((k, v)) = line.split_once('=') {
                let value = v.split('#').next().unwrap_or("").trim();
                pairs.push((k.trim().to_string(), value.to_string()));
            }
        }
    }
    found.then_some(pairs)
}

fn value(manifest: &str, header: &str, key: &str) -> Option<String> {
    section(manifest, header)?
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
}

/// A problem when `key` in `[header]` is not `expected`.
fn need(manifest: &str, header: &str, key: &str, expected: &str) -> Option<String> {
    let got = value(manifest, header, key);
    (got.as_deref() != Some(expected)).then(|| {
        format!(
            "[{header}] needs {key} = {expected} (it has {})",
            got.unwrap_or_else(|| "nothing".into())
        )
    })
}

/// The profile `crates/server/build.rs` builds the admin with.
pub const ADMIN_PROFILE: &str = "admin-wasm";

/// What is wrong with the size of what a release build makes: the profiles in the workspace manifest and the
/// profile the build script `script` (the text of `crates/server/build.rs`) builds the admin with.
pub fn size_problems(manifest: &str, script: &str) -> Vec<String> {
    let admin = format!("profile.{ADMIN_PROFILE}");
    let wants = [
        ("profile.release", "strip", "\"symbols\""),
        (admin.as_str(), "inherits", "\"release\""),
        (admin.as_str(), "opt-level", "\"z\""),
        (admin.as_str(), "lto", "true"),
        (admin.as_str(), "codegen-units", "1"),
        (admin.as_str(), "strip", "true"),
    ];
    let mut out: Vec<String> = wants
        .iter()
        .filter_map(|(header, key, expected)| need(manifest, header, key, expected))
        .collect();
    if !script.contains(&format!("const ADMIN_PROFILE: &str = \"{ADMIN_PROFILE}\";")) {
        out.push(format!(
            "crates/server/build.rs must build the admin with the profile {ADMIN_PROFILE}"
        ));
    }
    out
}

/// What is wrong with the profiles of a workspace manifest.
pub fn problems(manifest: &str) -> Vec<String> {
    let mut out = vec![];
    let mut want = |header: &str, key: &str, expected: &str| {
        out.extend(need(manifest, header, key, expected));
    };
    want("profile.dev", "debug", "\"line-tables-only\"");
    want("profile.dev", "split-debuginfo", "\"unpacked\"");
    want("profile.dev.package.\"*\"", "debug", "false");
    // A profile of its own for the tests must say the same; without one the tests use the dev profile.
    if section(manifest, "profile.test").is_some() {
        want("profile.test", "debug", "\"line-tables-only\"");
        want("profile.test", "split-debuginfo", "\"unpacked\"");
    }
    if section(manifest, "profile.test.package.\"*\"").is_some() {
        want("profile.test.package.\"*\"", "debug", "false");
    }
    // The release profile is not touched by this rule: it sets no debug info of its own.
    for header in ["profile.release", "profile.release.package.\"*\""] {
        for key in ["debug", "split-debuginfo"] {
            if let Some(v) = value(manifest, header, key) {
                out.push(format!("[{header}] must not set {key} (it has {v})"));
            }
        }
    }
    out
}
