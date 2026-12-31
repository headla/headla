//! Layer rules: which layer may name which library. `api` is HTTP only (no SQL), `services` holds
//! the business rules (no HTTP framework, no queries), `core` is pure (no async runtime, no database,
//! no process environment), and environment variables are read in one place, `server/src/config`.

/// Where the environment may be read.
pub const CONFIG_HOME: &str = "crates/server/src/config";

/// True when `needle` occurs in a line that is not a comment, not glued to the end of a longer name
/// (`_sqlx` and `my_env::var` do not count).
fn names(text: &str, needle: &str) -> bool {
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .any(|line| {
            line.match_indices(needle).any(|(at, _)| {
                line[..at]
                    .chars()
                    .next_back()
                    .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
            })
        })
}

/// `path: needle` for every file under `dir` that names one of the banned items.
fn banned(sources: &[(String, String)], dir: &str, needles: &[&str]) -> Vec<String> {
    let mut out = vec![];
    for (path, text) in sources.iter().filter(|(p, _)| p.starts_with(dir)) {
        for needle in needles.iter().filter(|n| names(text, n)) {
            out.push(format!("{path}: {needle}"));
        }
    }
    out
}

/// `api` has no SQL: no `sqlx`, no `sea_query`, no `headla_db`.
pub fn api_with_sql(sources: &[(String, String)]) -> Vec<String> {
    banned(
        sources,
        "crates/api/src/",
        &["sqlx::", "sea_query::", "headla_db::"],
    )
}

/// `services` has no HTTP and no queries: no `axum`, no `sqlx::query`.
pub fn services_with_http(sources: &[(String, String)]) -> Vec<String> {
    banned(sources, "crates/services/src/", &["axum::", "sqlx::query"])
}

/// `core` is pure: no `tokio`, no `sqlx`, no `std::env`.
pub fn core_with_io(sources: &[(String, String)]) -> Vec<String> {
    banned(
        sources,
        "crates/core/src/",
        &["tokio::", "sqlx::", "std::env"],
    )
}

/// The web admin does not call the rules the server enforces (the `rules_*` registries and the checks
/// of a saved field or a written value): they would add their code to the WebAssembly the browser loads
/// for nothing. The admin reads the descriptions (`controls::shared`) only.
pub fn admin_with_server_rules(sources: &[(String, String)]) -> Vec<String> {
    banned(
        sources,
        "admin/src/",
        &[
            "rules_shared",
            "rules_builtin",
            "check_field",
            "check_value",
            "check_new_field",
        ],
    )
}

/// The browser is called in one place of the admin, `admin/src/platform/`: nothing else names `web_sys`,
/// `js_sys` or `wasm_bindgen`. The files that still do are on the baseline and can only be removed.
pub fn admin_with_browser_calls(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(p, _)| p.starts_with("admin/src/") && !p.starts_with("admin/src/platform/"))
        .filter(|(_, text)| {
            ["web_sys::", "js_sys::", "wasm_bindgen"]
                .iter()
                .any(|needle| names(text, needle))
        })
        .map(|(p, _)| p.clone())
        .collect()
}

/// The groups of `admin/src/components/`: a component is an input, an overlay, a piece of navigation, a
/// way to show data, feedback or an icon. Nothing else sits directly under `components/`, except `mod.rs`.
pub const COMPONENT_GROUPS: [&str; 6] = [
    "data",
    "feedback",
    "icons",
    "inputs",
    "navigation",
    "overlays",
];

/// What sits directly under `components/` that is not `mod.rs` or a group folder. `entries` are the names
/// found there, with whether each is a folder.
pub fn loose_under_components(entries: &[(String, bool)]) -> Vec<String> {
    entries
        .iter()
        .filter(|(name, is_dir)| {
            name != "mod.rs" && !(*is_dir && COMPONENT_GROUPS.contains(&name.as_str()))
        })
        .map(|(name, _)| name.clone())
        .collect()
}

/// What a component of the admin must not reach: a feature, the calls of the API, the state of the app.
/// Components take props and emit events (`ARCHITECTURE.md`, "Admin layers").
pub const ABOVE_COMPONENTS: [&str; 3] = ["crate::features", "crate::api", "crate::app::state"];

/// Files under `admin/src/components/` that import something above them (a feature, the API, the state
/// of the app), as `path: what`.
pub fn components_reaching_up(sources: &[(String, String)]) -> Vec<String> {
    let mut out = vec![];
    for (path, text) in sources
        .iter()
        .filter(|(p, _)| p.starts_with("admin/src/components/"))
    {
        for needle in ABOVE_COMPONENTS {
            if names(text, needle) {
                out.push(format!("{path}: {needle}"));
            }
        }
    }
    out
}

/// Files outside the feature `x` that name something inside it with a path longer than
/// `crate::features::x::Name`: `crate::features::x::pages::...`. A feature is used through the names its
/// `mod.rs` exports, or through the alias of its `api` module (`use crate::features::x::api as x_api;`).
pub fn features_used_deeply(sources: &[(String, String)]) -> Vec<String> {
    let mut out = vec![];
    for (path, text) in sources.iter().filter(|(p, _)| p.starts_with("admin/src/")) {
        let own = path
            .strip_prefix("admin/src/features/")
            .and_then(|rest| rest.split('/').next());
        for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
            for (at, _) in line.match_indices("crate::features::") {
                let rest = &line[at + "crate::features::".len()..];
                let mut parts = rest.split("::");
                let (feature, name) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                let deeper = rest
                    .trim_start_matches(feature)
                    .trim_start_matches("::")
                    .trim_start_matches(name)
                    .starts_with("::");
                let is_alias = name == "api" && rest.contains(" as ");
                if feature.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                    && !feature.is_empty()
                    && Some(feature) != own
                    && deeper
                    && !is_alias
                {
                    out.push(format!("{path}: crate::features::{feature}::{name}::"));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The build helper that reads the two variables Cargo gives every build script (`CARGO_MANIFEST_DIR`
/// and `OUT_DIR`), so that no build script has to.
pub const BUILD_HELPER: &str = "crates/registry-build/";

/// The places other than [`CONFIG_HOME`] that may read the environment, and why: a build script reads what Cargo gives
/// it, an integration test reads where its database is, the test kit is the library of those tests, the test helper
/// reads the folder of the crate under test (`testroot`), and the self-test runner is a tool of its own that reads its
/// switches in one file (`env.rs`).
pub fn may_read_the_environment(path: &str) -> bool {
    path.starts_with(CONFIG_HOME)
        || path.starts_with(BUILD_HELPER)
        || path.starts_with("crates/arch/")
        || path.starts_with("crates/testkit/")
        || path.starts_with("crates/testroot/")
        || path == "crates/check/src/env.rs"
        || path.ends_with("/build.rs")
        || path.contains("/tests/")
}

/// What reads the environment: the standard library, and the log filter of `tracing-subscriber`, which looks up `RUST_LOG` by itself.
const ENV_READS: &[&str] = &[
    "env::var",
    "from_default_env",
    "try_from_default_env",
    "EnvFilter::from_env",
    "EnvFilter::try_from_env",
];

/// Files that read the environment where they may not (see [`may_read_the_environment`]). The arch crate itself
/// is exempt (it plants violations as text).
pub fn env_reads(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(p, _)| !may_read_the_environment(p))
        .filter(|(_, text)| ENV_READS.iter().any(|read| names(text, read)))
        .map(|(p, _)| p.clone())
        .collect()
}
