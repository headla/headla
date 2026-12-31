//! Build flags that pick CPU features (issue #311). RUSTSEC-2026-0620 hits only a build of `curve25519-dalek` that
//! enables its AVX-512 backend, through a `curve25519_dalek_backend` cfg, a `target-feature` or a `target-cpu` flag.
//! Headla builds with none of them, so the rule keeps it that way: no config, manifest, CI file or build script may
//! set one. A build script may still name a variable such as `RUSTFLAGS` to clear it, so the flag variables are
//! checked in the files that set them (not in `build.rs`).

/// Words that turn a CPU feature or a backend on, wherever they appear in a build input.
const CPU_FLAGS: &[&str] = &[
    "target-cpu",
    "target-feature",
    "target_feature",
    "avx512",
    "curve25519_dalek_backend",
];

/// Variables that carry compiler flags; a config file, a manifest or a CI job sets them, a build script only reads them.
const FLAG_VARIABLES: &[&str] = &["rustflags"];

/// Build inputs (path relative to the root, text) that turn on a CPU feature or set a compiler flag, one message each.
pub fn problems(inputs: &[(String, String)]) -> Vec<String> {
    let mut found = vec![];
    for (path, text) in inputs {
        let lower = text.to_ascii_lowercase();
        let variables: &[&str] = if path.ends_with("build.rs") {
            &[]
        } else {
            FLAG_VARIABLES
        };
        for needle in CPU_FLAGS.iter().chain(variables.iter()) {
            if lower.contains(needle) {
                found.push(format!("{path} sets {needle}"));
            }
        }
    }
    found
}
