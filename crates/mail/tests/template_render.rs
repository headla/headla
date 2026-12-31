//! Every built-in email template renders exactly as the copy recorded before the templates became a registry
//! (`template_render.golden.txt`): the subject, the text and the HTML of each, in English and in a language
//! that has no text of its own (it gets the English one), with a value written for every variable. A change to
//! a template is a change to what people receive, so the recorded file changes with it. To record the file
//! again after a deliberate change run
//! `cargo test -p headla-mail --test template_render -- --ignored bless`.

use headla_mail::Templates;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The built-in templates and the variables each one uses.
const TEMPLATES: [(&str, &[&str]); 10] = [
    ("invite", &["project", "name", "link", "minutes"]),
    ("reset", &["project", "link", "minutes"]),
    ("password_changed", &["project", "when"]),
    ("new_sign_in", &["project", "when", "device", "ip"]),
    (
        "email_change_confirm",
        &["project", "new_email", "link", "minutes"],
    ),
    ("email_change_notice", &["project", "new_email", "when"]),
    ("email_changed", &["project", "new_email", "when"]),
    (
        "sign_in_method_changed",
        &["project", "what", "provider", "when", "ip"],
    ),
    ("test", &["project"]),
    (
        "account_locked",
        &["project", "link", "minutes", "lock_minutes"],
    ),
];

fn values(names: &[&str]) -> BTreeMap<String, String> {
    names
        .iter()
        .map(|n| (n.to_string(), format!("<{n} & \"x\">")))
        .collect()
}

fn recorded() -> String {
    let mut out = String::new();
    for (name, vars) in TEMPLATES {
        for lang in ["en", "de"] {
            let shown = match Templates::default().render(name, lang, &values(vars)) {
                Ok(r) => format!(
                    "SUBJECT: {}\nTEXT:\n{}\nHTML:\n{}\nMESSAGE-ID: [{}]",
                    r.subject, r.text, r.html, r.message_id
                ),
                Err(e) => format!("REFUSED {e}"),
            };
            out.push_str(&format!("==== {name} {lang}\n{shown}\n"));
        }
    }
    out
}

fn golden_path() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("tests/template_render.golden.txt")
}

#[test]
fn every_template_renders_as_the_recorded_copy() {
    let now = recorded();
    headla_testroot::recorded::assert_same(&golden_path(), &now, 101);
}

#[test]
#[ignore = "writes the recorded file"]
fn bless() {
    headla_testroot::recorded::bless(&golden_path(), &recorded());
}
