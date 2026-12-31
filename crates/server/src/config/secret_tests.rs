//! Tests of the secrets that come from a file (issue #1502). A new file: the closest test, `the_variables_are_read_from_the_environment` in
//! `vars_tests.rs`, checks one set of values in one child process; here each secret of the table in `docs/install.md` gets refusals of its
//! own. `crates/arch/tests/env_table.rs` holds that table to the code, so a secret that is new is tested without an edit here.

use super::vars_tests::{child, CHILD};
use super::Config;
use headla_services::files::drivers::s3::{ACCESS_KEY, SECRET_KEY};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const NAME: &str =
    "config::secret_tests::every_secret_is_read_from_its_file_and_a_wrong_one_stops_the_start";
/// Names what the message of a refusal has to hold.
const EXPECTED: &str = "HEADLA_SECRET_TEST_EXPECTED";
/// Stands in every secret, and in a path that is a secret by mistake.
const SENTINEL: &str = "S3CR3T-sentinel";

/// The variables that are not marked as a secret although `Debug` does not show their value, under the reason why they hold none.
const NO_SECRET: &[(&str, &[&str])] = &[
    (
        "a switch, a format or a filter: only words that Headla knows",
        &[
            "HEADLA_DEMO",
            "HEADLA_DEV",
            "HEADLA_WORKERS",
            "HEADLA_MAIL",
            "HEADLA_LOG_FORMAT",
            "RUST_LOG",
        ],
    ),
    (
        "a number, or a list of media types",
        &[
            "HEADLA_ACTIVITY_RETENTION_DAYS",
            "HEADLA_FILES_MAX_BYTES",
            "HEADLA_FILES_TYPES",
            "HEADLA_MAX_LIMIT",
            "HEADLA_QUERY_SECONDS",
            "HEADLA_RATE_LIMIT",
            "HEADLA_RATE_LIMIT_WRITES",
            "HEADLA_REVISIONS_KEEP",
        ],
    ),
    (
        "the path of a file or a folder, not what is in it",
        &[
            "DATABASE_CA_FILE",
            "HEADLA_FILES_DIR",
            "HEADLA_LOG_EXPORT_FILE",
            "HEADLA_MAIL_DIR",
            "HEADLA_MAIL_TEMPLATES",
            "HEADLA_TLS_CERT",
            "HEADLA_TLS_KEY",
        ],
    ),
    (
        "names the store, whose key is in variables of its own that are marked",
        &[
            "HEADLA_FILES_S3_BUCKET",
            "HEADLA_FILES_S3_ENDPOINT",
            "HEADLA_FILES_S3_PREFIX",
            "HEADLA_FILES_S3_REGION",
        ],
    ),
    (
        "the address of a service that is asked without a key",
        &["HEADLA_PWNED_URL"],
    ),
];

/// The names in the first column of the table of `docs/install.md`: the ones that hold a secret (they have a `_FILE` form), and the others.
fn variables() -> (BTreeSet<String>, BTreeSet<String>) {
    let root = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"));
    let page = std::fs::read_to_string(root.join("../../docs/install.md")).unwrap();
    let table = page.split("### Environment variables").nth(1).unwrap();
    let table = table.split("\n#").next().unwrap();
    let cells = table
        .lines()
        .filter_map(|l| l.strip_prefix("| `")?.split(" | ").next());
    let names: BTreeSet<String> = cells
        .flat_map(|cell| cell.split('`').step_by(2))
        .map(String::from)
        .filter(|n| !n.is_empty())
        .collect();
    let of = |name: &String| name.strip_suffix("_FILE").map(String::from);
    let secrets: BTreeSet<String> = names
        .iter()
        .filter_map(of)
        .filter(|n| names.contains(n))
        .collect();
    let is_file = |n: &String| of(n).is_some_and(|n| secrets.contains(&n));
    let others = names
        .iter()
        .filter(|n| !secrets.contains(*n) && !is_file(n));
    let others = others.cloned().collect();
    (secrets, others)
}

/// A secret as an address with a password, so that `redact` finds what to hide.
fn value(name: &str) -> String {
    format!("x://u:{SENTINEL}@{}", name.to_lowercase())
}

/// Every secret came from its file, without its last line break; the files that are open to all are named and nothing is printed.
fn checks_with_every_secret_in_a_file() {
    let config = Config::from_env().unwrap();
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    let store = |name| {
        config
            .files_storage
            .value(name)
            .unwrap_or_default()
            .to_string()
    };
    let export = |name| {
        config
            .log_export
            .values("webhook")
            .get(name)
            .unwrap_or_default()
            .to_string()
    };
    let read = BTreeMap::from([
        ("DATABASE_URL", config.database_url.clone()),
        ("REDIS_URL", config.redis_url.clone()),
        ("HEADLA_SECRET", text(&config.secret.secret)),
        ("HEADLA_SECRET_PREVIOUS", text(&config.secret.previous)),
        ("HEADLA_DEMO_PASSWORD", text(&config.demo_password)),
        (ACCESS_KEY, store(ACCESS_KEY)),
        (SECRET_KEY, store(SECRET_KEY)),
        ("HEADLA_LOG_EXPORT_URL", export("HEADLA_LOG_EXPORT_URL")),
        (
            "HEADLA_LOG_EXPORT_SECRET",
            export("HEADLA_LOG_EXPORT_SECRET"),
        ),
    ]);
    let names: BTreeSet<String> = read.keys().map(|n| n.to_string()).collect();
    assert_eq!(names, variables().0, "every secret of the table is checked");
    for (name, found) in read {
        assert_eq!(found, value(name), "{name}");
    }
    let [warning] = &config.secret_warnings[..] else {
        panic!("one file is open to all: {:?}", config.secret_warnings);
    };
    for part in ["REDIS_URL_FILE", "/REDIS_URL ", "(0644)"] {
        assert!(warning.contains(part), "{part}: {warning}");
    }
    let secrets = r#"SecretVars { secret: Some("[redacted]"), previous: Some("[redacted]"), keyring_file: None }"#;
    let shown = format!("{:?}", config.secret);
    assert_eq!(shown, secrets, "it says which are set");
    let shown = format!("{config:?} {config:#?} {warning}");
    assert!(
        shown.contains("[redacted]") && !shown.contains(SENTINEL),
        "{shown}"
    );
}

/// The variables of `names` whose value, set by [`value`], does not stand in `shown`.
fn kept_out<'a>(shown: &str, names: &'a BTreeSet<String>) -> BTreeSet<&'a str> {
    let hidden = |name: &&String| !shown.contains(&format!("{:?}", value(name)));
    names.iter().filter(hidden).map(String::as_str).collect()
}

/// The settings print nothing hidden while only variables that are not marked as a secret are set, and the ones whose value they do not
/// print are the ones of [`NO_SECRET`]: whoever keeps a new one out of `Debug` has to mark it, or to say why it is no secret.
fn checks_with_every_other_variable_set() {
    let shown = format!("{:?}", Config::from_env().unwrap());
    let listed = NO_SECRET
        .iter()
        .flat_map(|(_, names)| names.iter().copied());
    assert_eq!(
        kept_out(&shown, &variables().1),
        listed.collect(),
        "left: the variables whose value Debug does not show; read a secret with `secret`, or list it in NO_SECRET with the reason"
    );
    assert!(shown.contains(SENTINEL), "the variables were set: {shown}");
    for hidden in ["[redacted]", "***"] {
        assert!(
            !shown.contains(hidden),
            "a variable that is kept out of Debug is read as a secret (vars::Secrets): {shown}"
        );
    }
}

fn checks_of_a_refusal() {
    let why = Config::from_env().unwrap_err();
    let expected = std::env::var(EXPECTED).unwrap();
    assert!(why.contains(&expected), "{expected}: {why}");
    assert!(!why.contains(SENTINEL), "{why}");
}

/// A folder with one file for each secret, closed to others but for the one of `REDIS_URL`.
fn files_of(secrets: &BTreeSet<String>) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("headla-secrets-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in secrets {
        let end = match name.as_str() {
            "DATABASE_URL" => "\r\n",
            "HEADLA_DEMO_PASSWORD" => "",
            _ => "\n",
        };
        let mode = if name == "REDIS_URL" { 0o644 } else { 0o640 };
        std::fs::write(dir.join(name), format!("{}{end}", value(name))).unwrap();
        std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(mode)).unwrap();
    }
    dir
}

/// The refusals of the secret `name`: both forms, a path that is the secret itself, an empty file and one that is not text.
fn refusals(name: &str, dir: &std::path::Path) {
    let by_file = format!("{name}_FILE");
    let refused = |expected: &str, direct: Option<&str>, path: &std::ffi::OsStr| {
        child(NAME, "refused", |c| {
            c.env(EXPECTED, expected).env(&by_file, path);
            c.env_remove(name).envs(direct.map(|d| (name, d)));
        });
    };
    let own = dir.join(name);
    let twice = format!("{name} and {by_file} are both set");
    refused(&twice, Some(&value(name)), own.as_os_str());
    let missing = format!("{by_file}: the file it names cannot be read");
    refused(&missing, None, value(name).as_ref());
    for (text, why) in [
        (&b" \n"[..], "is empty"),
        (&b"S3CR3T-sentinel\xff"[..], "cannot be read"),
    ] {
        let odd = dir.join("odd");
        std::fs::write(&odd, text).unwrap();
        refused(
            &format!("{by_file}: the file it names {why}"),
            Some(" "),
            odd.as_os_str(),
        );
    }
}

#[test]
fn every_secret_is_read_from_its_file_and_a_wrong_one_stops_the_start() {
    use std::os::unix::ffi::OsStrExt;
    match std::env::var(CHILD).as_deref() {
        Ok("files") => return checks_with_every_secret_in_a_file(),
        Ok("others") => return checks_with_every_other_variable_set(),
        Ok("refused") => return checks_of_a_refusal(),
        _ => {}
    }
    let (secrets, others) = variables();
    let dir = files_of(&secrets);
    child(NAME, "files", |c| {
        for name in &secrets {
            // A variable that is there but blank is not set.
            c.env(name, " ").env(format!("{name}_FILE"), dir.join(name));
        }
    });
    child(NAME, "others", |c| {
        secrets.iter().for_each(|name| {
            c.env_remove(name);
        });
        c.envs(others.iter().map(|name| (name, value(name))));
    });
    secrets.iter().for_each(|name| refusals(name, &dir));
    let garbled = std::ffi::OsStr::from_bytes(b"S3CR3T-sentinel\xff");
    child(NAME, "refused", |c| {
        c.env(EXPECTED, "HEADLA_SECRET is set, but it is not text");
        c.env("HEADLA_SECRET", garbled);
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// Issue #1785. The closest test, `every_secret_is_read_from_its_file_and_a_wrong_one_stops_the_start`, looks at the settings as they are,
/// which keep no secret out of `Debug` by mistake; here one is planted.
#[test]
fn a_variable_that_debug_leaves_out_is_found_also_beside_one_with_a_longer_name() {
    let names = ["HEADLA_X", "HEADLA_X_DSN", "HEADLA_Y"].map(String::from);
    let shown = format!(
        "Config {{ x_dsn: {:?}, y: {:?}, .. }}",
        value("HEADLA_X_DSN"),
        "x://u:***@headla_y"
    );
    let names = BTreeSet::from(names);
    assert_eq!(kept_out(&shown, &names), ["HEADLA_X", "HEADLA_Y"].into());
}
