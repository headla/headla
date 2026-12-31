//! The three texts that say where code goes agree: ARCHITECTURE.md ("Where code goes"), the builder
//! prompt (`docs/builder-prompt.md`) and CONTRIBUTING.md ("Where code goes"). The domain list and the
//! crate table are compared, no text still speaks of a migration, and the texts point at each other.

use headla_arch::crates::{known_crates, STANDALONE};
use headla_arch::docs::{
    crates_of_architecture, domains_of_architecture, domains_of_prompt, standalone_of_architecture,
};
use headla_arch::source_scan::root;
use std::collections::BTreeSet;
use std::fs;

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_builder_prompt_names_the_domains_of_architecture_md() {
    let architecture = domains_of_architecture(&read("ARCHITECTURE.md"));
    let prompt = domains_of_prompt(&read("docs/builder-prompt.md"));
    assert_eq!(architecture.len(), 17, "{architecture:?}");
    assert_eq!(architecture, prompt);
}

#[test]
fn the_crate_table_of_architecture_md_is_the_table_of_the_crate_rule() {
    let documented = crates_of_architecture(&read("ARCHITECTURE.md"));
    let rule: BTreeSet<String> = known_crates().into_iter().map(String::from).collect();
    assert_eq!(documented, rule);
    let standalone = standalone_of_architecture(&read("ARCHITECTURE.md"));
    assert_eq!(
        standalone,
        set(STANDALONE),
        "ARCHITECTURE.md \"Standalone crates\" and crates.rs"
    );
}

#[test]
fn no_text_speaks_of_a_migration_in_progress() {
    for path in [
        "ARCHITECTURE.md",
        "CONTRIBUTING.md",
        "docs/builder-prompt.md",
    ] {
        let text = read(path);
        for old in ["Migration status", "Target layout", "migration status"] {
            assert!(!text.contains(old), "{path} still says: {old}");
        }
    }
}

#[test]
fn the_texts_point_at_each_other_and_the_prompt_carries_the_rules() {
    let (architecture, contributing) = (read("ARCHITECTURE.md"), read("CONTRIBUTING.md"));
    let prompt = read("docs/builder-prompt.md");
    assert!(architecture.contains("docs/builder-prompt.md"));
    assert!(architecture.contains("## Where code goes"));
    assert!(contributing.contains("ARCHITECTURE.md") && contributing.contains("Where code goes"));
    assert!(prompt.contains("ARCHITECTURE.md"));
    assert!(contributing.contains("docs/builder-prompt.md"));
    for rule in [
        "is a registry entry",
        "Do not edit a list, enum, match, route or docs page",
        "300 lines",
        "no env::var",
        "the unchanged gate",
        "which domain and which registry",
    ] {
        assert!(prompt.contains(rule), "the builder prompt lacks: {rule}");
    }
}

#[test]
fn a_planted_mismatch_is_found() {
    let table = "### Domains\n\n| Domain | Owns |\n|---|---|\n| `auth` | x |\n| `users` | y |\n\n### Crates\n";
    assert_eq!(domains_of_architecture(table), set(&["auth", "users"]));
    let prompt = "Domains: auth,\n  users, files. Do not add";
    assert_eq!(domains_of_prompt(prompt), set(&["auth", "users", "files"]));
    assert_ne!(domains_of_architecture(table), domains_of_prompt(prompt));
    let crates = "### Crates\n\n| Crate | Role |\n|---|---|\n| `core` | a |\n| `access`, `cache` | b |\n\n### Next\n";
    assert_eq!(
        crates_of_architecture(crates),
        set(&["core", "access", "cache"])
    );
    let standalone = "### Standalone crates\n\n| Crate | Use |\n|---|---|\n| `testroot` | a |\n\nPlanned: `editor`.\n### Next\n";
    assert_eq!(standalone_of_architecture(standalone), set(&["testroot"]));
}

/// The example of a time limit in the guide on `update` joins the own-article condition and the date condition in one rule: row policies are
/// permissive, so a second rule of the same role would add to the first instead of limiting it (issue #1259). Closest test:
/// `no_text_speaks_of_a_migration_in_progress` (same file, reads a document); it checks other words, so it cannot be extended.
#[test]
fn the_guide_time_limit_example_joins_both_conditions_in_one_rule() {
    let guide = read("docs/guide.md");
    let (_, after) = guide
        .split_once("`now` is the moment of the request.")
        .unwrap_or_default();
    let section = after
        .split("\n- **Column grants**")
        .next()
        .unwrap_or_default();
    let flat = section.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        !flat.contains("lets an author change an article only in the first 7 days"),
        "the example still says the date condition alone limits an author"
    );
    assert!(
        flat.contains("add up"),
        "the guide must say that rules add up"
    );
    let block = section
        .split("```json")
        .nth(1)
        .and_then(|b| b.split("```").next())
        .unwrap_or_default();
    let rule: serde_json::Value = serde_json::from_str(block).expect("the example is JSON");
    let both = rule["_and"].as_array().expect("one `_and` rule");
    let own = serde_json::json!({"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}});
    let date = serde_json::json!({"date_created": {"_gte": {"_fn": "now", "offset": "-7d"}}});
    assert!(
        both.contains(&own),
        "`_and` lacks the own-article condition"
    );
    assert!(both.contains(&date), "`_and` lacks the date condition");
}

/// docs/backups.md makes the PostgreSQL roles that no dump holds before it loads one; a role it forgets stops the restore (issue #1381).
/// The page has one SQL block for a host, one for containers, one for our compose file and one for a PostgreSQL elsewhere. Each block is checked alone, so that one
/// does not hide what another lacks.
/// Closest test: `the_builder_prompt_names_the_domains_of_architecture_md` (same file, compares a list of a document with another text);
/// it reads the domains only, so it cannot be extended.
#[test]
fn the_backup_page_makes_every_database_role_and_is_linked() {
    let words = |text: &str| -> BTreeSet<String> {
        text.split("CREATE ROLE ")
            .skip(1)
            .filter_map(|after| after.split([' ', ';', '"']).next())
            .filter(|name| name.starts_with("headla_"))
            .map(String::from)
            .collect()
    };
    // The roles of each line that gives some to the account of Headla.
    let granted = |text: &str| -> Vec<BTreeSet<String>> {
        text.lines()
            .filter_map(|l| l.trim().strip_prefix("GRANT "))
            .filter_map(|l| l.strip_suffix(" TO headla WITH ADMIN OPTION;"))
            .map(|names| names.split(", ").map(String::from).collect())
            .collect()
    };
    let mut made = words(&read("migrations/0001_initial.sql"));
    let request = read("crates/core/src/access/role.rs");
    let named = request
        .lines()
        .filter(|l| l.starts_with("pub const DB_"))
        .filter_map(|l| l.split('"').nth(1));
    made.extend(named.map(String::from));
    assert_eq!(made.len(), 3, "the roles Headla makes: {made:?}");
    let page = read("docs/backups.md");
    let blocks: Vec<&str> = page
        .split("<<SQL\n")
        .skip(1)
        .filter_map(|after| after.split(" SQL\n").next())
        .filter(|sql| sql.contains("CREATE ROLE "))
        .collect();
    assert_eq!(
        blocks.len(),
        4,
        "host, containers, compose file, PostgreSQL elsewhere"
    );
    for sql in blocks {
        assert_eq!(words(sql), made, "the roles this block makes:\n{sql}");
        assert_eq!(
            granted(sql),
            [made.clone()],
            "the roles this block grants:\n{sql}"
        );
    }
    // The two ways to leave a superuser give the new account the same roles.
    let moved = granted(&read("docs/connections.md"));
    assert_eq!(moved, [made.clone(), made], "docs/connections.md");
    assert!(read("README.md").contains("(docs/backups.md)"));
    let upgrades = read("docs/upgrades.md");
    assert!(upgrades.contains("(backups.md#go-back-on-the-same-server)"));
    assert!(upgrades.contains("(backups.md#before-an-upgrade)"));
}

/// docs/backups.md says what a person with two-factor sign-in meets after a restore without the server secret (issue #1527), with the
/// answer the API gives. Closest test: `the_backup_page_makes_every_database_role_and_is_linked` (same page), which is about the SQL
/// blocks and the links; the two would fail for reasons that have nothing in common.
#[test]
fn the_backup_page_says_what_two_factor_sign_in_does_without_the_secret() {
    let page = read("docs/backups.md");
    let point = page
        .split("### What is lost without the secret")
        .nth(1)
        .and_then(|part| part.split("- **Two-factor sign-in**").nth(1))
        .and_then(|part| part.split("\n- **").next())
        .unwrap_or_default();
    let refused = headla_core::ApiError::InvalidOtp;
    let answer = format!("`{} {}`", refused.status(), refused.code());
    for said in [
        answer.as_str(),
        "wrong code",
        "recovery code still works",
        "administrator",
        "two_factor_key_not_opened",
    ] {
        assert!(point.contains(said), "`{said}` is missing in: {point}");
    }
}

/// The README is for somebody who sees Headla for the first time, so it stays one page (issue #2059); what it leaves out is in the guide.
/// The closest test is the one of the backup page; it reads links to one page only.
#[test]
fn the_readme_is_one_page_and_leads_to_the_guide() {
    let readme = read("README.md");
    let lines = readme.lines().count();
    assert!(lines <= 120, "README.md has {lines} lines");
    for page in ["install", "guide", "data-model", "security/README"] {
        assert!(readme.contains(&format!("](docs/{page}.md)")), "{page}");
    }
}
