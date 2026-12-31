//! How the release workflow (issue #7) publishes: a re-run finishes the draft a failed run left, only the highest released
//! version moves `latest` (the image tag and GitHub's latest release), the build uses the toolchain of `rust-toolchain.toml`, every
//! step that would write the time of the run into an asset gets the time of the commit (issue #1029), and every binary is built
//! twice and compared before it is packed (issue #1100).
//!
//! The closest tests are in `release_workflow.rs`, which reads the same workflow; it cannot be extended because it is near the
//! size limit. The `latest` rule itself is tested on planted tags in `release_script.rs`.

mod release_common;

use release_common::{jobs, read, workflow};

#[test]
fn a_rerun_finishes_the_release_a_failed_run_left() {
    let text = workflow();
    let at = |s: &str| {
        text.find(s)
            .unwrap_or_else(|| panic!("release.yml lacks {s}"))
    };
    let create = &text[at("gh release create")..];
    let end = create
        .lines()
        .position(|l| !l.trim_end().ends_with('\\'))
        .unwrap_or(0);
    let create = create.lines().take(end + 1).collect::<Vec<_>>().join("\n");
    assert!(
        at("gh release view \"$GITHUB_REF_NAME\"") < at("gh release create"),
        "a draft of a failed run is reused"
    );
    assert!(
        !create.contains("dist/"),
        "assets are uploaded once, by `upload --clobber`: {create}"
    );
    assert!(at("gh release upload \"$GITHUB_REF_NAME\" --clobber dist/*") < at("--draft=false"));
}

#[test]
fn only_the_highest_released_version_moves_latest() {
    let all = jobs(&workflow());
    let job = |n: &str| {
        all.iter()
            .find(|(name, _)| name == n)
            .map(|(_, t)| t.clone())
            .unwrap_or_default()
    };
    let check = job("check");
    assert!(
        check.contains("fetch-depth: 0"),
        "the check job reads every tag"
    );
    assert!(
        check.contains("release.py channel \"$v\" tags.txt")
            && check.contains("channel: ${{ steps.channel.outputs.channel }}")
    );
    let container = job("container");
    assert!(
        container.contains("CHANNEL: ${{ needs.check.outputs.channel }}"),
        "{container}"
    );
    assert!(container
        .contains("if [[ \"$CHANNEL\" == latest ]]; then tags+=(--tag \"$image:latest\"); fi"));
    let release = job("release");
    assert!(
        release.contains("CHANNEL: ${{ needs.check.outputs.channel }}"),
        "{release}"
    );
    assert!(release.contains("if [[ \"$CHANNEL\" == prerelease ]]; then pre=(--prerelease); fi"));
    assert!(
        release.contains("--latest=\"$latest\""),
        "GitHub's own latest mark follows the same rule"
    );
    assert!(
        !all.iter().any(|(_, t)| t.contains("*-*")),
        "no second, looser rule"
    );
}

#[test]
fn the_build_uses_the_toolchain_of_rust_toolchain_toml() {
    // A typed version would fall behind the file, and rustup builds with the file's toolchain, which then lacks the target.
    let (_, build) = jobs(&workflow())
        .into_iter()
        .find(|(n, _)| n == "build")
        .unwrap_or_default();
    assert!(!build.contains("toolchain:"), "{build}");
    assert!(
        build.contains("rustup toolchain install")
            && build.contains("rustup target add \"$TARGET\""),
        "{build}"
    );
}

#[test]
fn every_step_that_dates_an_asset_uses_the_time_of_the_commit() {
    // Closest test: `the_release_holds_the_generated_notes_the_checksums_and_an_sbom` in `release_workflow.rs`, which only names the
    // assets; that file is near the size limit. Without the variable cargo-cyclonedx writes the current time and a random serial
    // number into each SBOM, and SHA256SUMS lists the SBOMs.
    let text = workflow();
    for command in ["release.py package", "cargo cyclonedx"] {
        let steps: Vec<&str> = text
            .split("\n      - ")
            .filter(|step| step.contains(command))
            .collect();
        assert_eq!(steps.len(), 1, "one step runs {command}");
        let before = steps[0].split(command).next().unwrap_or_default();
        assert!(
            before.contains("export SOURCE_DATE_EPOCH=\"$(git log -1 --format=%ct)\""),
            "{command}: {}",
            steps[0]
        );
    }
}

#[test]
fn the_windows_linker_writes_no_time_into_the_binary() {
    // Closest test: `every_step_that_dates_an_asset_uses_the_time_of_the_commit`, which reads the steps of the workflow; the option
    // is set by the server's build script, so a rebuild outside the workflow gets it too, and no step names it.
    let script = read("crates/server/build.rs");
    let (_, body) = script
        .split_once("fn link_reproducibly() {")
        .unwrap_or_default();
    let body = body.split("\n}").next().unwrap_or_default();
    let lines: Vec<&str> = body.lines().map(str::trim).collect();
    let wanted = [
        "if env::var(\"CARGO_CFG_TARGET_ENV\").as_deref() == Ok(\"msvc\") {",
        "println!(\"cargo:rustc-link-arg-bins=/Brepro\");",
        "}",
    ];
    assert!(
        lines.windows(3).any(|w| w == wanted),
        "only the MSVC linker knows the option: {body}"
    );
    assert!(
        script.contains("\n    link_reproducibly();\n"),
        "the build script calls it"
    );
}

#[test]
fn every_binary_is_built_twice_and_compared_before_it_is_packed() {
    // Closest test: `every_target_is_built_with_the_admin_embedded` in `release_workflow.rs`, which holds the build command; that
    // file is near the size limit.
    let (_, build) = jobs(&workflow())
        .into_iter()
        .find(|(n, _)| n == "build")
        .unwrap_or_default();
    let command = "cargo build --release --locked -p headla --target ";
    let steps: Vec<&str> = build
        .split("\n      - ")
        .filter(|step| step.contains(command))
        .collect();
    assert_eq!(steps.len(), 2, "the binary is built twice: {build}");
    let again = steps[1];
    let mut from = 0;
    for part in [
        "cp \"$binary\" \"$RUNNER_TEMP/first-build\"",
        "cargo clean\n",
        command,
        "cmp \"$RUNNER_TEMP/first-build\" \"$binary\"",
    ] {
        let at = again[from..]
            .find(part)
            .unwrap_or_else(|| panic!("{part} is missing or out of order: {again}"));
        from += at + part.len();
    }
    assert!(
        !again.contains("\n        if:") && !again.contains("continue-on-error"),
        "for every target, and a difference stops the release: {again}"
    );
    assert!(
        build.find("cmp ") < build.find("release.py package"),
        "only a binary that passed is packed"
    );
}
