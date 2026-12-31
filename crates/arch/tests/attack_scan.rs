//! The verdict of the attack scan (issue #501, `.github/scripts/attack_scan.py verdict`) on planted ZAP reports: a finding of Medium or
//! High risk fails unless the rules file lists that alert, at that risk, for that method and path, with a reason; and the document the
//! API scan attacks names real objects.
//!
//! The closest test is `gate_script.rs`, which runs the script of the unchanged gate on planted numbers the same way; it cannot be
//! extended, because it is about that one script and its two numbers.

mod python_common;
mod release_common;

use headla_arch::source_scan::root;
use python_common::python;
use release_common::pins_of;
use std::fs;
use std::path::PathBuf;

/// A ZAP report with one alert: its reference, its risk (0 to 3) and the place it was found.
fn report(alert: &str, risk: u8, method: &str, uri: &str) -> String {
    format!(
        r#"{{"site": [{{"alerts": [{{"alertRef": "{alert}", "riskcode": "{risk}", "name": "A finding",
            "instances": [{{"method": "{method}", "uri": "{uri}", "evidence": ""}}]}}]}}]}}"#
    )
}

/// The verdict on `reports` under the rules file `rules`: whether it passed, and what it said.
fn verdict(name: &str, rules: &str, reports: &[&str]) -> (bool, String) {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("attack-scan-{}-{name}", std::process::id()));
    assert!(fs::create_dir_all(&dir).is_ok());
    assert!(fs::write(dir.join("rules.txt"), rules).is_ok());
    let files: Vec<String> = (0..reports.len()).map(|n| format!("{n}.json")).collect();
    for (file, text) in files.iter().zip(reports) {
        assert!(fs::write(dir.join(file), text).is_ok());
    }
    let script = root().join(".github/scripts/attack_scan.py");
    let script = script.display().to_string();
    let mut args = vec!["-I", script.as_str(), "verdict", "rules.txt"];
    args.extend(files.iter().map(String::as_str));
    let said = python(&args, &dir);
    let _ = fs::remove_dir_all(&dir);
    said
}

const USERS: &str = "http://127.0.0.1:9/users/7?a=b";

#[test]
fn a_medium_or_high_finding_that_no_rule_lists_fails() {
    for (risk, passes) in [(0, true), (1, true), (2, false), (3, false)] {
        let (ok, said) = verdict(
            &format!("risk-{risk}"),
            "# none\n",
            &[&report("40012", risk, "GET", USERS)],
        );
        assert_eq!(ok, passes, "risk {risk}: {said}");
        assert_eq!(said.contains("ATTACK_SCAN_OK"), passes, "{said}");
        assert_eq!(said.contains("NOT LISTED"), risk > 0, "{said}");
        assert!(said.contains("`GET /users/7`"), "{said}");
    }
}

#[test]
fn a_rule_accepts_its_own_alert_risk_method_and_path_only() {
    let found = report("10049-1", 2, "GET", USERS);
    for (rule, passes) in [
        ("10049-1 Medium GET /users/*", true),
        ("10049-1 Medium * /users/7", true),
        ("10049-1 Medium * *", true),
        ("10049-2 Medium GET /users/*", false),
        ("10049 Medium GET /users/*", false),
        ("10049-1 Low GET /users/*", false),
        ("10049-1 Medium POST /users/*", false),
        ("10049-1 Medium GET /users", false),
    ] {
        let name = format!("rule-{}", rule.replace(['/', '*', ' '], "_"));
        let (ok, said) = verdict(&name, &format!("{rule} # it is meant\n"), &[&found]);
        assert_eq!(ok, passes, "{rule}: {said}");
        assert_eq!(said.contains("it is meant |"), passes, "{rule}: {said}");
        assert_eq!(said.contains("Not seen in this run"), !passes, "{said}");
    }
}

/// The same place can hold a false finding in one parameter and a real one in another, so a rule can name the parameter.
#[test]
fn a_rule_that_names_a_parameter_accepts_that_parameter_only() {
    let found = |parameter: &str| {
        let named = format!(r#""param": "{parameter}", "evidence""#);
        report("6-5", 3, "GET", USERS).replace(r#""evidence""#, &named)
    };
    for (rule, parameter, passes) in [
        ("/users/*?width", "width", true),
        ("/users/*?width", "«id»", false),
        ("/users/*?«id»", "«id»", true),
        ("/users/*?width", "width2", false),
        ("/roles/*?width", "width", false),
        ("/users/*", "width", true),
    ] {
        let rules = format!("6-5 High GET {rule} # it is meant\n");
        let (ok, said) = verdict("parameter", &rules, &[&found(parameter)]);
        assert_eq!(ok, passes, "{rule} {parameter}: {said}");
        let place = format!("`GET /users/7?{parameter}`");
        assert!(said.contains(&place), "{rule} {parameter}: {said}");
    }
}

/// Every place needs its own decision; of a finding that has one, three places show enough.
#[test]
fn every_place_of_a_finding_that_no_rule_lists_is_shown() {
    let reports: Vec<String> = (1..=5)
        .map(|n| report("6-5", 3, "GET", &format!("http://127.0.0.1:9/users/{n}")))
        .collect();
    let reports: Vec<&str> = reports.iter().map(String::as_str).collect();
    for (rules, all) in [("", true), ("6-5 High GET /users/* # it is meant\n", false)] {
        let (_, said) = verdict("places", rules, &reports);
        assert_eq!(said.contains("`GET /users/5`"), all, "{said}");
        assert_eq!(said.contains("and 2 more"), !all, "{said}");
    }
}

#[test]
fn a_finding_of_any_report_fails_the_scan() {
    let (fine, bad) = (report("1", 0, "GET", USERS), report("2", 3, "GET", USERS));
    let (ok, said) = verdict("second", "", &[&fine, &bad]);
    assert!(!ok && said.contains("| High | 2 |"), "{said}");
}

#[test]
fn a_rule_without_a_reason_fails_the_scan() {
    let found = report("1", 0, "GET", USERS);
    for rule in [
        "10049-1 Medium GET /users/*",
        "10049-1 Medium GET /x #",
        "all # fine",
    ] {
        let (ok, said) = verdict("reason", rule, &[&found]);
        assert!(!ok && said.contains("line 1 of the rules file"), "{said}");
    }
}

#[test]
fn a_report_that_shows_nothing_fails_the_scan() {
    for (name, text) in [
        ("empty", ""),
        ("no-site", r#"{"site": []}"#),
        ("other", "{}"),
    ] {
        let (ok, said) = verdict(name, "", &[text]);
        assert!(!ok && said.contains("ATTACK_SCAN_FAILED"), "{name}: {said}");
    }
}

#[test]
fn every_rule_of_the_real_file_is_read() {
    let rules = fs::read_to_string(root().join(".github/attack-scan-rules.txt"));
    let rules = rules.unwrap_or_default();
    let written = rules
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let (ok, said) = verdict("real", &rules, &[&report("1", 0, "GET", USERS)]);
    assert!(ok, "{said}");
    let unused = said
        .lines()
        .filter(|l| l.starts_with("Not seen in this run"));
    assert_eq!(unused.count(), written.count(), "{said}");
}

/// Prepares the real OpenAPI document with made-up objects and prints its addresses, two bodies and the queries of a list.
const PREPARE: &str = "import json, sys
sys.path.insert(0, sys.argv[1])
import attack_scan, attack_scan_spec as spec, attack_scan_things as made
things = made.Things.__new__(made.Things)
kinds = [*made.MADE, 'files', 'assets', 'items', 'schedule', 'index', 'session']
things.ids = {(kind, number): f'{kind}-{number}' for kind in kinds for number in (1, 2)}
things.login, things.collections = {'email': 'real', 'password': 'p'}, ['articles']
document = json.load(open(sys.argv[2]))
ready = spec.documents(document, 'http://here', attack_scan.examples(), things)
for method, address in spec.addresses(ready[0]): print(method, address)
for path in ('/auth/login', '/roles'):
    print('BODY', path, json.dumps(ready[0]['paths'][path]['post']['requestBody']['content']['application/json']['example']))
for one in ready:
    asked = one['paths']['/items/{collection}']['get']['parameters']
    print('QUERY', *sorted(p['name'] for p in asked if p['in'] == 'query'))
    print('SERVER', one['servers'], *(f'{method} {path}' for path, item in one['paths'].items() for method, o in item.items()
        if o['operationId'] != document['paths'][path][method]['operationId']))
print('LEFT OUT', *sorted({p['name'] for item in document['paths'].values() for o in item.values()
    for p in o.get('parameters', []) if p['in'] == 'query' and not any(p['name'] in q for q in made.QUERIES)}))
";

#[test]
fn the_document_of_the_api_scan_names_real_objects() {
    let scripts = root().join(".github/scripts").display().to_string();
    let golden = root().join("crates/api/tests/openapi.golden.json");
    let golden = golden.display().to_string();
    let args = ["-I", "-B", "-c", PREPARE, scripts.as_str(), golden.as_str()];
    let (ok, said) = python(&args, &root());
    assert!(ok, "{said}");
    for line in [
        "GET /items/articles/items-2",
        "PATCH /items/articles/items-2",
        "DELETE /items/articles/items-1",
        "PATCH /collections/scanned_2",
        "POST /collections/scanned_4/rename",
        "PUT /fields/scanned_5",
        "GET /users/users-2/sessions",
        "PUT /roles/roles-2/access-policies/access-policies-2",
        "PUT /auth/providers/google",
        "DELETE /collections/scanned_3",
        "DELETE /users/users-2/sessions/session-2",
        "BODY /auth/login {\"email\": \"real\", \"password\": \"p\"}",
        "QUERY count fields filter limit locale offset search sort",
        "QUERY aggregate limit page",
        "QUERY after limit sort",
        "SERVER [{'url': 'http://here'}]",
        "LEFT OUT",
    ] {
        assert!(said.lines().any(|l| l == line), "no line `{line}`: {said}");
    }
    assert!(
        said.contains("BODY /roles {\"name\": \"Reviewer\""),
        "{said}"
    );
    assert!(!said.contains("/{"), "an address without a value: {said}");
}

/// What `check-pins.sh` says of a tree with the install script `zap-tools.sh` of this version and checksum.
fn pins(name: &str, version: &str, sum: &str) -> String {
    let dir = std::env::temp_dir().join(format!("zap-pins-{}-{name}", std::process::id()));
    let scripts = dir.join(".github/scripts");
    assert!(fs::create_dir_all(&scripts).is_ok());
    let check = root().join(".github/scripts/check-pins.sh");
    assert!(fs::copy(check, scripts.join("check-pins.sh")).is_ok());
    let tools = format!("ZAP_VERSION=\"{version}\"\nZAP_SHA256=\"{sum}\"\n");
    assert!(fs::write(scripts.join("zap-tools.sh"), tools).is_ok());
    pins_of(&dir)
}

// The closest tests are those of `merge_gate_pins.rs`, which hold the tool of the merge gate to its pin; they plant no scanner.
// The planted tree has nothing else that is pinned, so only what the script says of the scanner counts.
#[test]
fn the_scanner_is_pinned_to_an_exact_version_and_a_checksum() {
    let (sum, version, checksum) = ("0a".repeat(32), "ZAP is not pinned", "has no SHA-256");
    for (name, pin, sum, loose, short) in [
        ("exact", "=2.17.1", sum.as_str(), false, false),
        ("loose", "2.17", &sum, true, false),
        ("short", "=2.17.1", "0a0a", false, true),
    ] {
        let said = pins(name, pin, sum);
        assert_eq!(said.contains(version), loose, "{name}: {said}");
        assert_eq!(said.contains(checksum), short, "{name}: {said}");
    }
}
