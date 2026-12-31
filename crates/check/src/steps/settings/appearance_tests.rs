//! Every password a step gives an account works under the longest rule a step sets (issue #446). This extends the test
//! `the_password_of_the_lock_account_meets_the_longest_rule_a_step_sets` of `steps/auth/account_lock.rs`, which held only the lock
//! account's password: the passwords of the setup, sign-in, user page and mail steps were 15 to 17 characters and were refused
//! while a stopped step left the rule at 20 (the invite and reset steps failed for that). The test reads the real step files, so a new short password is found too.

use super::LONGEST_RULE;
use crate::steps::settings::kept::tests::step_sources;

/// The places where a step writes a password an account gets: a constant, the body of a new account, the boxes of the pages that
/// set a password, and the helper of the mail steps that chooses one on the page of an emailed link.
const GIVEN: [&str; 7] = [
    "PASSWORD: &str =",
    "\"password\":",
    "[data-testid=setup-password]\",",
    "[data-testid=new-password]\",",
    "[data-testid=repeat-password]\",",
    "[data-testid=user-password]\",",
    "choose(a, &mail,",
];

/// Short passwords that are short on purpose, as (step file, password, reason).
const SHORT_ON_PURPOSE: [(&str, &str, &str); 3] = [
    ("auth/setup.rs", "short", "the setup page must refuse a weak password"),
    ("ui/phone/setup.rs", "short", "the setup page on a phone must refuse a weak password"),
    ("system/problems.rs", "wrong", "a sign-in with a wrong password, never an account's password"),
];

/// The string literals written right after one of [`GIVEN`] in `text`, with their line.
fn given_passwords(text: &str) -> Vec<(usize, String)> {
    let mut out = vec![];
    for marker in GIVEN {
        for (at, _) in text.match_indices(marker) {
            let rest = text[at + marker.len()..].trim_start();
            let Some(body) = rest.strip_prefix('"') else { continue };
            let Some(end) = body.find('"') else { continue };
            out.push((text[..at].matches('\n').count() + 1, body[..end].to_string()));
        }
    }
    out
}

/// The passwords shorter than `rule` in `files`, as `file:line "password"`.
fn too_short(files: &[(String, String)], rule: usize) -> Vec<String> {
    let mut out = vec![];
    for (name, text) in files {
        for (line, password) in given_passwords(text) {
            let on_purpose = SHORT_ON_PURPOSE.iter().any(|(f, p, _)| f == name && *p == password);
            if password.chars().count() < rule && !on_purpose {
                out.push(format!("{name}:{line} {password:?}"));
            }
        }
    }
    out
}

/// The places where a step sets the project's password rule: the body of a settings save and the box of the Settings page.
const RULE_SET: [&str; 2] = ["\"password_min_length\":", "[data-testid=password-length-input]\","];

/// The rules a step sets in `text`, with their line: a number, a number in quotes, or [`LONGEST_RULE`] by name or path; anything else is
/// returned as an error naming the line, so a rule this test cannot read is never skipped (review of issue #446).
fn rules_set(text: &str) -> Result<Vec<(usize, usize)>, String> {
    let mut out = vec![];
    for marker in RULE_SET {
        for (at, _) in text.match_indices(marker) {
            let line = text[..at].matches('\n').count() + 1;
            let rest = text[at + marker.len()..].trim_start().trim_start_matches(['"', '&']);
            // A path such as `super::appearance::LONGEST_RULE` is read by its last name.
            let path: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == ':').collect();
            let word = path.rsplit("::").next().unwrap_or_default();
            let rule = match word {
                "LONGEST_RULE" => LONGEST_RULE,
                w => w.parse().map_err(|_| format!("line {line}: a rule this test cannot read: {w:?}"))?,
            };
            out.push((line, rule));
        }
    }
    Ok(out)
}

/// The longest rule any of `files` sets, or the places it cannot be read.
fn longest_rule_set(files: &[(String, String)]) -> Result<usize, Vec<String>> {
    let (mut longest, mut unread) = (0, vec![]);
    for (name, text) in files {
        match rules_set(text) {
            Ok(rules) => longest = rules.iter().map(|(_, r)| *r).fold(longest, usize::max),
            Err(e) => unread.push(format!("{name} {e}")),
        }
    }
    if unread.is_empty() { Ok(longest) } else { Err(unread) }
}

#[test]
fn the_rules_a_step_sets_are_read_from_literals_quotes_and_the_constant() {
    let text = "json!({\"password_min_length\": 25});\na.set_value(\n    \"[data-testid=password-length-input]\",\n    \"16\",\n);\n\
                json!({\"password_min_length\": super::appearance::LONGEST_RULE});\na.set_value(\"[data-testid=password-length-input]\", &LONGEST_RULE.to_string());";
    assert_eq!(rules_set(text), Ok(vec![(1, 25), (6, LONGEST_RULE), (3, 16), (7, LONGEST_RULE)]));
    assert_eq!(
        rules_set("json!({\"password_min_length\": rule})"),
        Err("line 1: a rule this test cannot read: \"rule\"".into())
    );
}

#[test]
fn no_step_sets_a_rule_longer_than_the_longest_rule() {
    assert_eq!(longest_rule_set(&step_sources()), Ok(LONGEST_RULE), "the longest rule a step sets is not `LONGEST_RULE`");
}

#[test]
fn the_passwords_a_step_writes_are_found_also_split_over_lines() {
    let text = "const PASSWORD: &str = \"abc\";\nlet b = json!({\"password\": \"de f\"});\n\
                a.type_into(\n    \"[data-testid=new-password]\",\n    \"ghi\",\n)";
    let found: Vec<String> = given_passwords(text).into_iter().map(|(l, p)| format!("{l} {p}")).collect();
    assert_eq!(found, ["1 abc", "2 de f", "4 ghi"]);
}

#[test]
fn every_password_a_step_gives_an_account_meets_the_longest_rule_a_step_sets() {
    // The rule is read from the step files, not taken from the constant: a step that sets a longer one is measured too.
    let files = step_sources();
    let rule = longest_rule_set(&files).unwrap_or_else(|unread| panic!("{unread:?}"));
    let short = too_short(&files, rule);
    assert!(short.is_empty(), "shorter than the rule of {rule} a step sets: {short:?}");
}
