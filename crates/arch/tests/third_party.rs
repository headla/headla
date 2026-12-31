//! Third-party files keep their licences (issue #9), over the real tree and on planted text: every bundled font,
//! icon set, vendored script and data list is named in `NOTICE` with a licence file beside it, and the licences the
//! release's third-party list accepts (`.github/licences/about.toml`) are the ones `cargo deny` allows
//! (`deny.toml`). A new file: the
//! closest tests are `arabic_has_a_bundled_fallback_for_its_language_only` in `styles.rs`, which checks
//! that `NOTICE` names Noto Sans Arabic and that `OFL-Noto.txt` exists, and `the_lucide_icon_set_is_the_recorded_release`
//! in the server's `lucide_pin.rs`. Both check one named asset; this rule finds every bundled third-party file by
//! itself, and `styles.rs` has no room left under the 300-line limit.

mod merge_gate_helpers;

use headla_arch::source_scan::{root, tracked_paths};
use headla_arch::third_party::{asset_problems, licence_list_problems};
use merge_gate_helpers::{run, scratch, write};

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Every tracked path, relative to the root.
fn paths() -> Vec<String> {
    tracked_paths()
        .into_iter()
        .filter_map(|p| Some(p.strip_prefix(root()).ok()?.display().to_string()))
        .collect()
}

fn planted(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|p| p.to_string()).collect()
}

#[test]
fn every_bundled_third_party_file_is_in_notice_with_its_licence() {
    let paths = paths();
    for path in [
        "admin/assets/fonts/InterVariable.woff2",
        "crates/check/vendor/axe-core/axe.min.js",
        "crates/core/data/common-base.txt",
    ] {
        assert!(
            paths.iter().any(|p| p == path),
            "the rule does not see {path}"
        );
    }
    assert_eq!(
        asset_problems(&paths, &read("NOTICE")),
        Vec::<String>::new()
    );
}

#[test]
fn a_bundled_file_without_notice_or_licence_is_found() {
    let tree = planted(&[
        "admin/assets/fonts/Inter.woff2",
        "admin/assets/fonts/OFL.txt",
        "admin/assets/fonts/New.ttf",
        "admin/assets/fonts/README.md",
        "crates/check/vendor/tool/tool.js",
        "crates/core/data/list.txt",
        "crates/core/data/LICENSE-list.txt",
        "admin/assets/brand/headla-mark.svg",
    ]);
    // `/admin/lucide/LICENSE.txt` is an address the server answers on, not a path; a folder may be named; a README is
    // Headla's own note.
    let notice = "The font (admin/assets/fonts/Inter.woff2), licence admin/assets/fonts/OFL.txt.\n\
        The tool is crates/check/vendor/tool/tool.js. The list: crates/core/data/list.txt, served at\n\
        /admin/lucide/LICENSE.txt. The lists are in crates/core/data. Gone: crates/core/data/old.txt.";
    assert_eq!(
        asset_problems(&tree, notice),
        vec![
            "admin/assets/fonts/New.ttf: a bundled third-party file that NOTICE does not name by its path",
            "crates/check/vendor/tool/: holds third-party files but no licence file that NOTICE names",
            "crates/core/data/: holds third-party files but no licence file that NOTICE names",
            "NOTICE: names crates/core/data/old.txt, which is not in the tree",
        ]
    );
}

#[test]
fn the_release_list_accepts_the_licences_cargo_deny_allows() {
    assert_eq!(
        licence_list_problems(&read("deny.toml"), &read(".github/licences/about.toml")),
        Vec::<String>::new()
    );
}

/// The release writes its licence list, and CI writes it on every pull request, so a crate whose licence text cannot be
/// found fails before a release.
#[test]
fn the_release_and_ci_write_the_third_party_licences() {
    let script = "sh .github/scripts/third-party-licenses.sh";
    assert!(
        read(".github/scripts/release-baseline.sh")
            .contains(&format!("{script} release/THIRD-PARTY-LICENSES.html")),
        "release-baseline.sh writes release/THIRD-PARTY-LICENSES.html"
    );
    assert!(
        read(".github/workflows/ci.yml").contains(script),
        "CI runs {script}"
    );
    assert!(read(".github/scripts/third-party-licenses.sh").contains("--locked --fail"));
    assert!(
        read(".github/scripts/third-party-licenses.sh")
            .contains("sh .github/scripts/bundled-licences.sh"),
        "the list holds the bundled files' licences"
    );
    // A tagged release gets the list as a file of its own, written again from the tagged commit, among the assets that
    // the checksums cover and that the release uploads.
    let release = read(".github/workflows/release.yml");
    for need in [
        "tags: [\"v*\"]",
        format!("{script} \"$RUNNER_TEMP/THIRD-PARTY-LICENSES.html\"").as_str(),
        "cmp \"$RUNNER_TEMP/THIRD-PARTY-LICENSES.html\" release/THIRD-PARTY-LICENSES.html",
        "cp \"$RUNNER_TEMP/THIRD-PARTY-LICENSES.html\" dist/THIRD-PARTY-LICENSES.html",
        "gh release upload \"$GITHUB_REF_NAME\" --clobber dist/*",
    ] {
        assert!(release.contains(need), "release.yml lacks `{need}`");
    }
    // The list depends only on Cargo.lock and the crate sources: cargo-about fetches no licence text from the network, so
    // the tag's `cmp` cannot fail on remote data that changed or a host that cannot be reached.
    let list = read(".github/scripts/third-party-licenses.sh");
    let fetch = list.find("cargo fetch --locked").unwrap_or(usize::MAX);
    let offline = list.find("cargo about generate --offline").unwrap_or(0);
    assert!(
        fetch < offline,
        "third-party-licenses.sh fetches the locked crates, then runs cargo-about offline"
    );
    let at = |s: &str| release.find(s).unwrap_or(usize::MAX);
    assert!(
        at("dist/THIRD-PARTY-LICENSES.html") < at("release.py checksums dist"),
        "the list is in dist/ before SHA256SUMS is written"
    );
}

/// Run `bundled-licences.sh` on a planted repository holding `NOTICE`, the files `extra` and the crate list `crates`
/// (the HTML cargo-about writes); the exit code, what it said, and the HTML it wrote (empty when none).
fn bundled(
    name: &str,
    notice: &str,
    crates: &str,
    extra: &[(&str, &str)],
) -> (i32, String, String) {
    let dir = scratch(&format!("bundled-{name}"));
    let script = read(".github/scripts/bundled-licences.sh");
    let mut files = vec![
        (".github/scripts/bundled-licences.sh", script.as_str()),
        ("NOTICE", notice),
        ("crates.html", crates),
    ];
    files.extend_from_slice(extra);
    write(&dir, &files);
    let args = [
        ".github/scripts/bundled-licences.sh",
        "crates.html",
        "out.html",
    ];
    let (code, said) = run(&dir, "sh", &args, &[]);
    let html = std::fs::read_to_string(dir.join("out.html")).unwrap_or_default();
    (code, said, html)
}

const CRATES: &str = "<h2>MIT</h2>\n<!-- bundled-files -->\n</body>\n";
const LICENCES: [(&str, &str); 3] = [
    ("admin/assets/fonts/OFL.txt", "Font <licence> & terms\n"),
    ("crates/core/data/LICENSE-list.txt", "List licence\n"),
    ("crates/core/data/list.txt", "password\n"),
];

/// The bundled-file step of `third-party-licenses.sh` (run without cargo-about): each licence file `NOTICE` names goes,
/// escaped, where the crate list holds its marker; a missing licence file or a marker that is not there exactly once
/// fails the step instead of writing a list without the bundled licences. Closest test: `pins_with` in
/// `merge_gate_pins.rs` (a script run on a planted repository); it runs another script, on other planted files.
#[test]
fn the_bundled_licences_go_into_the_list_once_and_a_missing_one_fails() {
    let notice = "Fonts: admin/assets/fonts/OFL.txt. Lists (crates/core/data/list.txt), licence\n\
        crates/core/data/LICENSE-list.txt; served at /admin/lucide/LICENSE.txt.\n";
    let (code, said, html) = bundled("ok", notice, CRATES, &LICENCES);
    assert_eq!(code, 0, "{said}");
    let font =
        "<h3>admin/assets/fonts/OFL.txt</h3>\n<pre>Font &lt;licence&gt; &amp; terms\n</pre>\n";
    let list = "<h3>crates/core/data/LICENSE-list.txt</h3>\n<pre>List licence\n</pre>\n";
    assert_eq!(html, format!("<h2>MIT</h2>\n{font}{list}</body>\n"));

    let gone = format!("{notice}Old: crates/core/data/LICENSE-old.txt\n");
    let (code, said, html) = bundled("gone", &gone, CRATES, &LICENCES);
    assert_eq!((code, html.as_str()), (1, ""), "{said}");
    assert!(
        said.contains("NOTICE names crates/core/data/LICENSE-old.txt, which is missing"),
        "{said}"
    );

    for (name, crates) in [
        ("none", "<h2>MIT</h2>\n<!-- bundled -->\n"),
        ("twice", &CRATES.repeat(2)[..]),
    ] {
        let (code, said, html) = bundled(name, notice, crates, &LICENCES);
        assert_eq!((code, html.as_str()), (1, ""), "{name}: {said}");
        assert!(
            said.contains("about.hbs must hold the line <!-- bundled-files --> once"),
            "{name}: {said}"
        );
    }
}

/// A pull request that changes only `NOTICE` runs CI: `NOTICE` is the input of the bundled-file rule and of the list.
#[test]
fn ci_runs_when_only_notice_changes() {
    let ci = read(".github/workflows/ci.yml");
    let ignored: Vec<&str> = ci.lines().filter(|l| l.contains("paths-ignore")).collect();
    assert!(
        !ignored.is_empty(),
        "ci.yml has no paths-ignore lines to check"
    );
    for line in ignored {
        assert!(
            !line.contains("\"NOTICE\""),
            "CI skips a change to NOTICE: {line}"
        );
    }
}

#[test]
fn a_licence_allowed_in_one_list_only_is_found() {
    let deny = "[graph]\nallow = [\"x\"]\n[licenses]\nallow = [\n    \"MIT\",\n    # a comment \"GPL-3.0\"\n    \"ISC\",\n]\n\
        exceptions = [\n    { crate = \"smartstring\", allow = [\"MPL-2.0\"] },\n    { crate = \"headla\", allow = [\"FSL-1.1-ALv2\"] },\n]\n";
    let about = "accepted = [\n    \"MIT\",\n    \"Zlib\",\n]\nprivate = { ignore = true }\n\n\
        [smartstring]\naccepted = [\"MPL-2.0\"]\n\n[tiny-keccak]\naccepted = [\"CC0-1.0\"]\n";
    assert_eq!(
        licence_list_problems(deny, about),
        vec![
            "deny.toml allows ISC, which about.toml does not accept",
            "about.toml accepts Zlib, which deny.toml does not allow",
            "deny.toml lets headla use [\"FSL-1.1-ALv2\"], which about.toml does not",
            "about.toml lets tiny-keccak use [\"CC0-1.0\"], which deny.toml does not",
        ]
    );
}
