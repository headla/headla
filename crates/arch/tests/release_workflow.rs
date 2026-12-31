//! The release workflow (issue #7): a pushed version tag builds the single binaries (the admin embedded) for the five targets,
//! publishes a small container image to GHCR, and makes a GitHub release with the notes, the checksums and an SBOM. These tests
//! hold the workflow and `deploy/Dockerfile` to that, and each job to the least it needs.
//!
//! The closest test is `every_workflow_asks_for_the_least_it_needs` in `repository.rs`; it holds the top-level permissions of every
//! workflow and stays as it is. These rules read only the release workflow's jobs, and `repository.rs` is near the size limit.

mod release_common;

use headla_arch::source_scan::root;
use release_common::{jobs, pins_of, read, workflow};
use std::fs;

/// The image's recipe lives in `deploy/`, a top-level folder ARCHITECTURE.md names (no stray top-level files).
const DOCKERFILE: &str = "deploy/Dockerfile";

const TARGETS: [&str; 5] = [
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
];

#[test]
fn only_a_pushed_version_tag_starts_a_release() {
    let text = workflow();
    let on = text.split("\non:\n").nth(1).unwrap_or("");
    let on = on.split("\n\n").next().unwrap_or("");
    assert_eq!(
        on.trim(),
        "push:\n    tags: [\"v*\"]",
        "release.yml: the trigger"
    );
    assert!(
        text.contains("release.py check-tag \"$GITHUB_REF_NAME\""),
        "the tag must name the workspace version"
    );
}

#[test]
fn every_target_is_built_with_the_admin_embedded() {
    let text = workflow();
    for target in TARGETS {
        assert!(
            text.contains(&format!("target: {target}")),
            "release.yml does not build {target}"
        );
    }
    assert!(
        read("rust-toolchain.toml").contains("targets = [\"wasm32-unknown-unknown\"]"),
        "the admin is built for wasm32 by the server's build script, with the toolchain of rust-toolchain.toml"
    );
    assert!(
        text.contains("TARGET: ${{ matrix.target }}")
            && text.contains("rustup target add \"$TARGET\""),
        "the platform's target is added to that toolchain"
    );
    assert!(text.contains("cargo build --release --locked -p headla --target ${{ matrix.target }}"));
    assert!(
        text.contains("release.py package"),
        "each binary is packed with its licence"
    );
}

#[test]
fn linux_binaries_are_built_on_a_glibc_the_image_has() {
    // The image is Debian 12 (glibc 2.36); Ubuntu 22.04 links against glibc 2.35, so its binaries run there and on older systems.
    let text = workflow();
    let (_, build) = jobs(&text)
        .into_iter()
        .find(|(n, _)| n == "build")
        .unwrap_or_default();
    assert!(
        build.contains("os: ubuntu-22.04\n") && build.contains("os: ubuntu-22.04-arm\n"),
        "{build}"
    );
    assert!(
        !build.contains("ubuntu-latest") && !build.contains("ubuntu-24"),
        "a newer glibc would not run in the image"
    );
    assert!(read(DOCKERFILE).contains("distroless/cc-debian12"));
}

#[test]
fn the_image_is_small_pinned_and_runs_without_privileges() {
    let docker = read(DOCKERFILE);
    let from: Vec<&str> = docker.lines().filter(|l| l.starts_with("FROM ")).collect();
    assert!(!from.is_empty(), "Dockerfile has no FROM");
    for line in &from {
        assert!(
            line.contains("@sha256:"),
            "a base image without its digest: {line}"
        );
    }
    assert!(
        docker.contains("\nUSER nonroot"),
        "the image runs as an unprivileged user"
    );
    assert!(
        docker.contains(
            "COPY --chown=nonroot:nonroot --chmod=700 headla-files /var/lib/headla/files"
        ),
        "the files folder belongs to that user, so a volume mounted there can be written, and to no other (issue #1497)"
    );
    assert!(docker.contains("ENTRYPOINT [\"/headla\"]"));
    assert!(
        !docker.contains("\nRUN "),
        "nothing is built in the image: it gets the release binary"
    );
    let text = workflow();
    assert!(
        text.contains("image=\"ghcr.io/${GITHUB_REPOSITORY,,}\""),
        "GHCR names are lower case"
    );
    assert!(text.contains("--platform linux/amd64,linux/arm64") && text.contains("--push"));
    assert!(
        text.contains(&format!("--file {DOCKERFILE} ")),
        "the workflow builds the image from {DOCKERFILE}"
    );
    assert!(
        read("ARCHITECTURE.md").contains("\ndeploy/ "),
        "ARCHITECTURE.md names the deploy/ folder in its map"
    );
}

#[test]
fn the_release_holds_the_generated_notes_the_checksums_and_an_sbom() {
    let text = workflow();
    assert!(
        text.contains("gh release create") && text.contains("--draft"),
        "assets are added to a draft first"
    );
    assert!(
        text.contains("--generate-notes"),
        "the merged pull requests are listed"
    );
    assert!(
        text.contains("--notes-file"),
        "after the version's section of CHANGELOG.md"
    );
    assert!(text.contains("release.py checksums"), "SHA256SUMS");
    assert!(
        text.contains("tool: cargo-cyclonedx@0.5.10"),
        "the SBOM tool, at one exact version"
    );
    assert!(
        text.contains("cargo cyclonedx --format json"),
        "the SBOM is made from Cargo.lock"
    );
    for sbom in ["sbom.cdx.json", "admin-sbom.cdx.json"] {
        assert!(
            text.contains(&format!("dist/headla-$v-{sbom}\"")),
            "{sbom} is a release asset"
        );
    }
    assert!(
        text.contains("--draft=false"),
        "the release is published once every asset is there"
    );
}

#[test]
fn each_job_asks_only_for_the_writes_it_makes() {
    let all = jobs(&workflow());
    assert!(
        all.len() >= 3,
        "{:?}",
        all.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    for (name, text) in &all {
        let releases = text.contains("gh release create")
            || text.contains("gh release upload")
            || text.contains("gh release edit");
        assert_eq!(
            text.contains("contents: write"),
            releases,
            "{name}: contents: write only to change the release"
        );
        assert_eq!(
            text.contains("packages: write"),
            text.contains("--push"),
            "{name}: packages: write only to push the image"
        );
    }
}

#[test]
fn the_job_reader_finds_jobs_and_ignores_nested_keys() {
    let planted = "name: x\njobs:\n  one:\n    runs-on: a\n    steps:\n      - run: b\n  two:\n    runs-on: c\n";
    let found = jobs(planted);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].0, "one");
    assert!(found[0].1.contains("- run: b") && !found[0].1.contains("runs-on: c"));
}

/// Runs `check-pins.sh` in a planted repository that holds `dockerfile` and a release workflow with `buildkit` and the SBOM
/// scanner `generator`: what it said.
fn pins_said(name: &str, dockerfile: &str, buildkit: &str, generator: &str) -> String {
    let dir = std::env::temp_dir().join(format!("pins-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    assert!(
        fs::create_dir_all(dir.join(".github/scripts")).is_ok()
            && fs::create_dir_all(dir.join(".github/workflows")).is_ok()
            && fs::create_dir_all(dir.join("deploy")).is_ok()
    );
    let script =
        fs::read_to_string(root().join(".github/scripts/check-pins.sh")).unwrap_or_default();
    let flow = format!(
        "jobs:\n  container:\n    steps:\n      - run: docker buildx create --driver-opt image={buildkit}\n      \
         - run: docker buildx build --attest type=sbom,generator={generator} --push context\n"
    );
    for (file, text) in [
        (".github/scripts/check-pins.sh", script.as_str()),
        (DOCKERFILE, dockerfile),
        (".github/workflows/release.yml", &flow),
    ] {
        assert!(fs::write(dir.join(file), text).is_ok());
    }
    let out = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&dir)
        .status();
    assert!(out.is_ok_and(|s| s.success()), "git is needed");
    pins_of(&dir)
}

#[test]
fn the_pin_check_refuses_a_release_image_without_its_digest() {
    let said = pins_said(
        "loose",
        "FROM debian:12\n",
        "moby/buildkit:v1",
        "docker/buildkit-syft-scanner:1",
    );
    assert!(said.contains("Release images without a digest"), "{said}");
    assert!(
        said.contains("FROM debian:12")
            && said.contains("moby/buildkit:v1")
            && said.contains("generator=docker/buildkit-syft-scanner:1 "),
        "{said}"
    );
    let digest = "@sha256:0000000000000000000000000000000000000000000000000000000000000000";
    let said = pins_said(
        "pinned",
        &format!("FROM debian:12{digest}\n"),
        &format!("moby/buildkit:v1{digest}"),
        &format!("docker/buildkit-syft-scanner:1{digest}"),
    );
    assert!(!said.contains("Release images without a digest"), "{said}");
}

#[test]
fn the_image_sbom_is_made_by_a_pinned_scanner() {
    // `--sbom=true` would pull BuildKit's default scanner by a moving tag; the workflow names it with its digest instead.
    // Closest test: `the_image_is_small_pinned_and_runs_without_privileges`, which holds the other pins; it is already near
    // the 50-line function limit, so this rule stands on its own.
    let text = workflow();
    assert!(
        !text.contains("--sbom="),
        "the scanner is named, not left to BuildKit"
    );
    let generator = text
        .split("--attest type=sbom,generator=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or("");
    assert!(
        generator.starts_with("docker/buildkit-syft-scanner:") && generator.contains("@sha256:"),
        "the SBOM scanner with its tag and digest: {generator:?}"
    );
}
