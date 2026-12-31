//! CPU-feature build flags over the real tree and on planted text (issue #311). The closest test is `build_profile.rs`, which
//! holds the same kind of rule over the workspace manifest; it stays on the profile, because this rule reads the config
//! files, the CI jobs and the build scripts too, which that test does not open.

use headla_arch::build_flags::problems;
use headla_arch::source_scan::files;

/// Every build input: the manifests, the cargo config, the CI files and the build scripts (path relative to the root, text).
fn build_inputs() -> Vec<(String, String)> {
    files("", &["toml", "yml", "yaml", "sh", "rs"])
        .into_iter()
        .filter(|(p, _)| {
            !p.starts_with(".git/") && (!p.ends_with(".rs") || p.ends_with("build.rs"))
        })
        .collect()
}

fn planted(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn no_build_input_turns_on_a_cpu_feature_or_sets_a_compiler_flag() {
    assert_eq!(problems(&build_inputs()), Vec::<String>::new());
}

#[test]
fn the_scan_reads_the_inputs_it_is_meant_to_check() {
    let inputs = build_inputs();
    for path in [
        "Cargo.toml",
        ".cargo/config.toml",
        ".github/workflows/ci.yml",
        "crates/server/build.rs",
    ] {
        assert!(
            inputs.iter().any(|(p, _)| p == path),
            "the scan does not read {path}, so a flag there would pass"
        );
    }
}

#[test]
fn a_planted_flag_in_config_ci_or_a_manifest_is_found() {
    let inputs = [
        planted(
            ".cargo/config.toml",
            "[build]\nrustflags = [\"-C\", \"target-cpu=native\"]\n",
        ),
        planted(
            ".github/workflows/ci.yml",
            "env:\n  RUSTFLAGS: -C target-feature=+avx512f\n",
        ),
        planted(
            "crates/services/Cargo.toml",
            "[target.'cfg(all())'] rustflags = []\n",
        ),
    ];
    assert_eq!(
        problems(&inputs),
        vec![
            ".cargo/config.toml sets target-cpu",
            ".cargo/config.toml sets rustflags",
            ".github/workflows/ci.yml sets target-feature",
            ".github/workflows/ci.yml sets avx512",
            ".github/workflows/ci.yml sets rustflags",
            "crates/services/Cargo.toml sets rustflags",
        ]
    );
}

#[test]
fn a_planted_backend_cfg_in_a_build_script_is_found() {
    let script = "println!(\"cargo:rustc-cfg=curve25519_dalek_backend=\\\"avx512\\\"\");";
    assert_eq!(
        problems(&[planted("crates/server/build.rs", script)]),
        vec![
            "crates/server/build.rs sets avx512",
            "crates/server/build.rs sets curve25519_dalek_backend",
        ]
    );
}

#[test]
fn a_build_script_that_only_clears_the_flag_variables_passes() {
    let script = "cmd.env_remove(\"RUSTFLAGS\").env_remove(\"CARGO_ENCODED_RUSTFLAGS\");";
    assert_eq!(
        problems(&[planted("crates/server/build.rs", script)]),
        Vec::<String>::new()
    );
}

#[test]
fn a_profile_without_cpu_flags_passes() {
    let manifest = "[profile.dev]\nopt-level = 1\ndebug = \"line-tables-only\"\n";
    assert_eq!(
        problems(&[planted("Cargo.toml", manifest)]),
        Vec::<String>::new()
    );
}
