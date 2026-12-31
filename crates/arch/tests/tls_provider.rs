//! One TLS crypto provider, aws-lc-rs with post-quantum key exchange first (issue #951), over the real tree and on
//! planted text. A new file: the closest test is `build_flags.rs`, which scans build inputs for CPU flags by plain
//! words; this rule reads the dependency lines of the manifests, the bans of `deny.toml` and the Rust sources, so it
//! needs inputs and messages of its own.

use headla_arch::source_scan::{files, manifests, rust_sources};
use headla_arch::tls_provider::problems;

fn planted(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

/// The workspace manifest, every crate's manifest, `deny.toml` and the Rust sources.
fn inputs() -> Vec<(String, String)> {
    let mut all: Vec<_> = files("", &["toml"])
        .into_iter()
        .filter(|(p, _)| p == "Cargo.toml" || p == "deny.toml")
        .collect();
    all.extend(manifests());
    all.extend(rust_sources());
    all
}

/// The good root manifest and deny file the planted cases start from.
fn good() -> Vec<(String, String)> {
    vec![
        planted(
            "Cargo.toml",
            "[workspace.dependencies]\nrustls = { version = \"=0.23.49\", default-features = false, features = [\"aws_lc_rs\", \"prefer-post-quantum\", \"std\"] }\n",
        ),
        planted(
            "deny.toml",
            "[bans]\ndeny = [\n    { crate = \"ring\", reason = \"no ML-KEM\" },\n]\n",
        ),
    ]
}

#[test]
fn every_tls_connection_uses_aws_lc_rs_and_ring_is_banned() {
    let inputs = inputs();
    for path in ["Cargo.toml", "deny.toml", "crates/server/Cargo.toml"] {
        assert!(
            inputs.iter().any(|(p, _)| p == path),
            "the rule does not read {path}"
        );
    }
    assert_eq!(problems(&inputs), Vec::<String>::new());
}

#[test]
fn the_good_planted_tree_passes() {
    let mut tree = good();
    // A commented-out line and a section header name no dependency, so they give no problem.
    tree.push(planted(
        "crates/net/Cargo.toml",
        "[dependencies]\n# old = { version = \"1\", features = [\"ring\"] }\n#ring = \"=0.17.14\"\n",
    ));
    assert_eq!(problems(&tree), Vec::<String>::new());
}

#[test]
fn a_crate_that_turns_the_ring_provider_on_again_is_found() {
    let mut tree = good();
    tree.push(planted(
        "crates/net/Cargo.toml",
        "[dependencies]\nhyper-rustls = { workspace = true, features = [\"ring\"] }\n",
    ));
    tree.push(planted(
        "crates/db/Cargo.toml",
        "[dependencies]\nsqlx = { workspace = true, features = [\"tls-rustls-ring-webpki\"] }\nring = \"=0.17.14\"\n",
    ));
    tree.push(planted(
        "crates/mail/Cargo.toml",
        "[dependencies]\nlettre = { workspace = true, features = [\"tokio1-rustls-tls\"] }\n",
    ));
    assert_eq!(
        problems(&tree),
        vec![
            "crates/net/Cargo.toml: hyper-rustls turns on the ring provider (feature ring)",
            "crates/db/Cargo.toml: sqlx turns on the ring provider (feature tls-rustls-ring-webpki)",
            "crates/db/Cargo.toml: depends on ring",
            "crates/mail/Cargo.toml: lettre turns on the ring provider (feature tokio1-rustls-tls)",
        ]
    );
}

#[test]
fn rustls_without_post_quantum_a_lifted_ban_and_code_that_picks_ring_are_found() {
    let ring_path = ["rustls::crypto::", "ring::default_provider()"].concat();
    let tree = vec![
        planted(
            "Cargo.toml",
            "[workspace.dependencies]\nrustls = { version = \"=0.23.49\", features = [\"aws_lc_rs\"] }\n",
        ),
        planted("deny.toml", "[bans]\nwildcards = \"deny\"\n"),
        planted(
            "deny.toml",
            "[bans]\ndeny = [\n    { crate = \"openssl\" },\n]\n",
        ),
        planted(
            "deny.toml",
            "[bans]\nskip = [\n    { crate = \"ring\" },\n]\n",
        ),
        planted("crates/cache/src/lib.rs", &format!("let p = {ring_path};\n")),
        planted("crates/arch/src/tls_provider.rs", &format!("// {ring_path}\n")),
    ];
    assert_eq!(
        problems(&tree),
        vec![
            "Cargo.toml: rustls must have the features aws_lc_rs and prefer-post-quantum",
            "deny.toml: ring is not banned",
            "deny.toml: ring is not banned",
            "deny.toml: ring is not banned",
            "crates/cache/src/lib.rs: uses the ring provider of rustls",
        ]
    );
}
