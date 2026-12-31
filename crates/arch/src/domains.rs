//! Domain rule: a layer groups its code in folders named after the domains of `ARCHITECTURE.md` ("one set of
//! names on every layer"). A layer may lack a domain, but may not have a folder outside the list. `core` also
//! has the folders of the vocabulary every domain shares (`error`, `net`, `time`).

/// The domains of `ARCHITECTURE.md`, in its order.
pub const DOMAINS: &[&str] = &[
    "auth",
    "users",
    "access",
    "model",
    "presentation",
    "items",
    "search",
    "files",
    "i18n",
    "views",
    "mail",
    "jobs",
    "automations",
    "settings",
    "activity",
    "transfer",
    "system",
];

/// The folders `core` has besides the domains: the API error, the network rules and the time maths.
pub const CORE_SHARED: &[&str] = &["error", "net", "time"];

/// The loose files `core/src` may have at its top: the crate root, the registry code every family uses, and the
/// tests of the root.
pub const CORE_ROOT_FILES: &[&str] = &[
    "lib.rs",
    "registry.rs",
    "registry_tests.rs",
    "debug_tests.rs",
];

/// The folders `services` has besides the domains: the shared plumbing and the fakes of the tests.
pub const SERVICES_SHARED: &[&str] = &["shared", "testing"];

/// The loose files `services/src` may have at its top: the wiring and the tests of the root.
pub const SERVICES_ROOT_FILES: &[&str] = &["lib.rs", "debug_tests.rs"];

/// The folder `api` has besides the domains: the HTTP plumbing.
pub const API_SHARED: &[&str] = &["http"];

/// The loose files `api/src` may have at its top: the wiring and the tests of the root.
pub const API_ROOT_FILES: &[&str] = &["lib.rs", "debug_tests.rs"];

/// The folder the self-test steps have besides the domains: the admin's shell and components.
pub const STEPS_SHARED: &[&str] = &["ui"];

/// The loose files `check/src/steps` may have at its top: the list of steps, the steps that carry their own run, and their tests.
pub const STEPS_ROOT_FILES: &[&str] = &["mod.rs", "steps_tests.rs", "auto.rs", "auto_tests.rs"];

/// What is wrong at the top of a layer: `entries` is (name, is a folder); a folder must be a domain or one of
/// `shared_dirs`, a loose file one of `root_files`.
fn layout_problems(
    layer: &str,
    entries: &[(String, bool)],
    (shared_dirs, root_files): (&[&str], &[&str]),
) -> Vec<String> {
    let mut out: Vec<String> = entries
        .iter()
        .filter_map(|(name, is_dir)| {
            let name = name.as_str();
            let known = if *is_dir {
                DOMAINS.contains(&name) || shared_dirs.contains(&name)
            } else {
                root_files.contains(&name)
            };
            (!known).then(|| {
                let what = if *is_dir { "folder" } else { "file" };
                format!("{layer}/{name}: a {what} that is not a domain")
            })
        })
        .collect();
    out.sort();
    out
}

/// What is wrong at the top of `core/src`: a folder that is not a domain or a shared folder, and a loose file
/// that is not on the list.
pub fn core_layout_problems(entries: &[(String, bool)]) -> Vec<String> {
    layout_problems("crates/core/src", entries, (CORE_SHARED, CORE_ROOT_FILES))
}

/// What is wrong at the top of `services/src`, by the same rule.
pub fn services_layout_problems(entries: &[(String, bool)]) -> Vec<String> {
    layout_problems(
        "crates/services/src",
        entries,
        (SERVICES_SHARED, SERVICES_ROOT_FILES),
    )
}

/// What is wrong at the top of `api/src`, by the same rule.
pub fn api_layout_problems(entries: &[(String, bool)]) -> Vec<String> {
    layout_problems("crates/api/src", entries, (API_SHARED, API_ROOT_FILES))
}

/// What is wrong at the top of `check/src/steps`, by the same rule.
pub fn steps_layout_problems(entries: &[(String, bool)]) -> Vec<String> {
    layout_problems(
        "crates/check/src/steps",
        entries,
        (STEPS_SHARED, STEPS_ROOT_FILES),
    )
}
