//! The repository files that GitHub reads (issue #213): who owns which paths, how dependencies are kept up to date without losing
//! their exact pins, what the security policy promises, what the templates ask of a contributor, that every workflow asks for the
//! least it needs, and that the protections that wait for the public repository are written down.

use headla_arch::source_scan::root;
use std::fs;

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

/// The rules of a CODEOWNERS file: (pattern, owners), comments and blank lines left out.
fn rules(text: &str) -> Vec<(String, Vec<String>)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut words = l.split_whitespace().map(String::from);
            let pattern = words.next().unwrap_or_default();
            (pattern, words.collect())
        })
        .collect()
}

/// An owner GitHub accepts: `@user`, `@org/team` or an email address.
fn is_owner(word: &str) -> bool {
    match word.strip_prefix('@') {
        Some(name) => {
            let parts: Vec<&str> = name.split('/').collect();
            parts.len() <= 2 && parts.iter().all(|p| !p.is_empty() && !p.contains(' '))
        }
        None => word.contains('@') && word.contains('.'),
    }
}

#[test]
fn every_path_has_an_owner_so_every_pull_request_asks_for_a_review() {
    let all = rules(&read(".github/CODEOWNERS"));
    assert!(!all.is_empty(), ".github/CODEOWNERS is missing or empty");
    for (pattern, owners) in &all {
        assert!(!owners.is_empty(), "the pattern {pattern} has no owner");
        assert!(owners.iter().all(|o| is_owner(o)), "{pattern}: {owners:?}");
    }
    assert_eq!(
        all[0].0, "*",
        "the first rule covers every path; later rules may name others"
    );
}

#[test]
fn the_owner_words_are_read_as_github_reads_them() {
    for ok in ["@headla-dev", "@headla/maintainers", "someone@example.com"] {
        assert!(is_owner(ok), "{ok}");
    }
    for bad in ["headla-dev", "@", "@a/b/c", "@/team", "plain"] {
        assert!(!is_owner(bad), "{bad}");
    }
    let found = rules("# who\n\n*  @a @b/c\n/docs/ x@y.org\n");
    assert_eq!(found.len(), 2);
    assert_eq!(
        found[0],
        ("*".to_string(), vec!["@a".to_string(), "@b/c".to_string()])
    );
}

/// The `updates:` blocks of a Dependabot file: the text of each, from its `- package-ecosystem:` line.
fn updates(text: &str) -> Vec<String> {
    let mut blocks: Vec<String> = vec![];
    for line in text.lines() {
        if line.trim_start().starts_with("- package-ecosystem:") {
            blocks.push(String::new());
        }
        if let Some(b) = blocks.last_mut() {
            b.push_str(line);
            b.push('\n');
        }
    }
    blocks
}

fn block_for<'a>(blocks: &'a [String], ecosystem: &str, directory: &str) -> Option<&'a String> {
    blocks.iter().find(|b| {
        b.contains(&format!("package-ecosystem: \"{ecosystem}\""))
            && b.contains(&format!("directory: \"{directory}\""))
    })
}

#[test]
fn dependencies_are_updated_weekly_in_one_pull_request_for_each_ecosystem_and_keep_their_exact_pins(
) {
    let text = read(".github/dependabot.yml");
    assert!(text.contains("version: 2"));
    let blocks = updates(&text);
    for (ecosystem, directory) in [("cargo", "/"), ("cargo", "/admin"), ("github-actions", "/")] {
        let b = block_for(&blocks, ecosystem, directory)
            .unwrap_or_else(|| panic!("no update of {ecosystem} in {directory}"));
        assert!(
            b.contains("interval: \"weekly\""),
            "{ecosystem} {directory}: weekly"
        );
        assert!(
            b.contains("groups:") && b.contains("patterns:"),
            "{ecosystem} {directory}: grouped"
        );
        assert!(
            b.contains("open-pull-requests-limit:"),
            "{ecosystem} {directory}: a limit"
        );
        assert!(
            b.contains("commit-message:") && b.contains("prefix:"),
            "{ecosystem} {directory}: Conventional Commits"
        );
    }
    // A requirement like `=1.2.3` stays exact only when the file is told to increase it, not to widen it.
    for directory in ["/", "/admin"] {
        let b = block_for(&blocks, "cargo", directory).map_or("", String::as_str);
        assert!(
            b.contains("versioning-strategy: increase"),
            "cargo {directory}: exact pins stay exact"
        );
    }
    assert_eq!(blocks.len(), 3, "only the ecosystems the project uses");
}

#[test]
fn the_blocks_of_a_dependabot_file_are_found_by_ecosystem_and_directory() {
    let text = "version: 2\nupdates:\n  - package-ecosystem: \"cargo\"\n    directory: \"/\"\n  - package-ecosystem: \"github-actions\"\n    directory: \"/\"\n";
    let blocks = updates(text);
    assert_eq!(blocks.len(), 2);
    assert!(block_for(&blocks, "cargo", "/").is_some());
    assert!(block_for(&blocks, "cargo", "/admin").is_none());
    assert!(block_for(&blocks, "github-actions", "/").is_some());
}

#[test]
fn the_security_policy_names_the_security_address_and_a_response_time() {
    let text = words("SECURITY.md");
    assert!(
        text.contains("security@headla.com"),
        "SECURITY.md names security@headla.com"
    );
    assert!(
        text.contains("within 3 working days"),
        "SECURITY.md promises an answer in a number of days"
    );
    assert!(
        !text.contains("contact@headla.com"),
        "no other address for a vulnerability"
    );
    assert!(
        text.contains("Do not open a public issue"),
        "and says what not to do"
    );
    // The times for the repair of a library (issue #1510), written as aims.
    for row in [
        "| Critical | within 7 days |",
        "| High | within 14 days |",
        "| Medium | within 30 days |",
        "| Low | with the next release |",
    ] {
        assert!(text.contains(row), "SECURITY.md lacks the row {row}");
    }
    assert!(
        text.contains("These times are aims, not a promise"),
        "SECURITY.md writes the times as aims"
    );
}

/// A text with its line breaks and repeated spaces taken out, because the lines of these files are wrapped.
fn words(path: &str) -> String {
    let text = read(path);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Issue #128: a new test. The closest one, `the_security_policy_names_the_security_address_and_a_response_time`, reads
// only SECURITY.md and refuses the contact address that this policy has to name.
#[test]
fn the_name_policy_says_how_to_ask_and_is_linked_from_the_readme_and_the_contributing_guide() {
    let policy = words("TRADEMARKS.md");
    for need in [
        "contact@headla.com",
        "written permission",
        "different name",
        "(LICENSE.md)",
    ] {
        assert!(policy.contains(need), "TRADEMARKS.md lacks: {need}");
    }
    for file in ["README.md", "CONTRIBUTING.md"] {
        assert!(words(file).contains("(TRADEMARKS.md)"), "{file}: no link");
    }
    assert!(words("README.md").contains("name and the logo are reserved"));
}

#[test]
fn the_templates_ask_for_the_dco_sign_off_and_the_ai_disclosure() {
    let pull = read(".github/PULL_REQUEST_TEMPLATE.md");
    assert!(pull.contains("git commit -s") && pull.contains("AI tools were used"));
    for file in ["bug_report.yml", "feature_request.yml"] {
        let text = read(&format!(".github/ISSUE_TEMPLATE/{file}"));
        assert!(
            text.contains("type: markdown"),
            "{file}: a note before the questions"
        );
        assert!(
            text.contains("Developer Certificate of Origin") && text.contains("git commit -s"),
            "{file}: the sign-off"
        );
        assert!(text.contains("AI tools"), "{file}: the AI disclosure");
    }
}

#[test]
fn every_workflow_asks_for_the_least_it_needs() {
    let dir = root().join(".github/workflows");
    let mut seen = 0;
    for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yml") {
            continue;
        }
        seen += 1;
        let text = fs::read_to_string(&path).unwrap_or_default();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let top = text.split("\njobs:").next().unwrap_or("");
        assert!(
            top.contains("\npermissions:\n  contents: read"),
            "{name}: top-level permissions are read-only"
        );
        assert!(!text.contains("write-all"), "{name}: no write-all");
        assert!(
            !text.contains("pull_request_target"),
            "{name}: pull_request_target runs with a token and secrets on code from a fork"
        );
    }
    assert!(seen > 0, "no workflow found");
}

#[test]
fn the_dco_check_leaves_the_commits_of_dependabot_to_the_maintainer_who_merges_them() {
    let ci = read(".github/workflows/ci.yml");
    let dco = ci.split("  dco:").nth(1).unwrap_or("");
    assert!(
        dco.contains("github.actor != 'dependabot[bot]'"),
        "Dependabot's commits carry no Signed-off-by"
    );
    assert!(dco.contains("github.event_name == 'pull_request'"));
}

#[test]
fn what_waits_for_the_public_repository_is_written_down_where_the_launch_issue_points() {
    let text = read("docs/launch-protections.md");
    for need in [
        "ruleset on `main`",
        "pull requests",
        "code-owner review",
        "required checks",
        "linear history",
        "force pushes",
        "conversations",
        "tag ruleset",
        "`v*`",
        "Secret scanning",
        "push protection",
        "Private vulnerability reporting",
        "CodeQL",
        "least-privilege",
        "commit hashes",
        "first-time contributors",
    ] {
        assert!(
            text.contains(need),
            "docs/launch-protections.md does not mention {need}"
        );
    }
    assert!(
        read("README.md").contains("docs/launch-protections.md")
            || read("CONTRIBUTING.md").contains("docs/launch-protections.md")
    );
}
