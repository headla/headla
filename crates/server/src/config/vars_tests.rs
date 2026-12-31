//! Tests of the variables the server reads from its environment (the files of issue #290 and every other one in `vars/`). A new file:
//! the closest test, `the_configuration_prints_without_the_passwords_in_its_addresses_or_the_demo_password` in `config/mod.rs`, reads the
//! environment the test runner was given and cannot set a variable of its own. Setting one in this process would race every other test
//! that reads the environment, so the test runs itself again as a child process with the variables set, and the child checks what it reads.

use super::vars::*;
use crate::export::Settings;
use headla_core::net::address::web_address_fault;
use headla_mail::Mode;
use headla_services::files::choice::DRIVER;
use headla_services::files::drivers::s3::{BUCKET, ENDPOINT, SECRET_KEY};

/// Set in the child process only (`set`, `off` or `garbled`): the test then checks the values instead of starting a child.
pub(super) const CHILD: &str = "HEADLA_VARS_TEST_CHILD";
/// The full name of the test, as the child is asked to run it.
const NAME: &str = "config::vars_tests::the_variables_are_read_from_the_environment";

/// Every variable of `vars/` with the value the `set` child is given.
const SET: &[(&str, &str)] = &[
    ("HEADLA_FILES_MAX_BYTES", "1048576"),
    ("HEADLA_FILES_TYPES", "image/png,image/*"),
    (DRIVER, "s3"),
    (ENDPOINT, "http://127.0.0.1:9000"),
    (BUCKET, "pictures"),
    (SECRET_KEY, "S3CR3T-sentinel"),
    ("HEADLA_SECRET", "secret-now"),
    ("HEADLA_SECRET_PREVIOUS", "secret-before"),
    ("HEADLA_KEYRING_FILE", "keyring.txt"),
    ("HEADLA_LOG_EXPORT_FILE", "activity.jsonl"),
    ("HEADLA_LOG_FORMAT", "json"),
    ("RUST_LOG", "headla=debug"),
    ("HEADLA_PWNED_URL", "https://pwned.example.com/range"),
    ("HEADLA_OUTBOUND_HOSTS", "*.example.com"),
    ("HEADLA_REVISIONS_KEEP", "7"),
    ("HEADLA_MAX_LIMIT", "25000"),
    ("HEADLA_ACTIVITY_RETENTION_DAYS", "30"),
    ("HEADLA_DEV", "1"),
    ("HEADLA_QUERY_SECONDS", "45"),
    ("HEADLA_ALLOWED_ORIGINS", "https://www.example.com"),
    ("HEADLA_TRUSTED_PROXIES", "10.0.0.0/8"),
    ("HEADLA_PROXY_HEADER", "forwarded"),
    ("HEADLA_ALLOW_PLAINTEXT", "redis"),
    ("HEADLA_RATE_LIMIT", "61"),
    ("HEADLA_RATE_LIMIT_WRITES", "13"),
    ("HEADLA_DEMO", "1"),
    ("HEADLA_WORKERS", "0"),
    ("HEADLA_MAIL", "smtp"),
    ("DB_SCHEMA", "shop"),
    ("DATABASE_URL", "postgres://u@db.example.com/h"),
    ("REDIS_URL", "redis://cache.example.com"),
    ("DATABASE_CA_FILE", "ca.pem"),
    ("HEADLA_DEMO_PASSWORD", "one for all"),
    ("HEADLA_PUBLIC_URL", " https://cms.example.com "),
    ("HEADLA_MAIL_TEMPLATES", "texts"),
    ("HEADLA_TLS_CERT", "cert.pem"),
    ("HEADLA_TLS_KEY", "key.pem"),
];

/// The variables of `SET` that count as not set when they are blank.
const BLANK: &[(&str, &str)] = &[
    ("DATABASE_URL", ""),
    ("REDIS_URL", " "),
    ("DATABASE_CA_FILE", ""),
    ("HEADLA_SECRET", ""),
    ("HEADLA_SECRET_PREVIOUS", " \n"),
    ("HEADLA_DEMO_PASSWORD", " "),
    ("HEADLA_PUBLIC_URL", ""),
    ("HEADLA_MAIL_TEMPLATES", ""),
    ("HEADLA_TLS_CERT", ""),
    ("HEADLA_TLS_KEY", ""),
];

fn text(value: &str) -> Option<String> {
    Some(value.to_string())
}

fn checks_with_every_variable_set() {
    assert_eq!(files_vars(), (text("1048576"), text("image/png,image/*")));
    let config = super::Config::from_env().unwrap();
    let storage = &config.files_storage;
    assert_eq!(storage.driver(), "s3");
    assert_eq!(storage.value(ENDPOINT), Some("http://127.0.0.1:9000"));
    assert_eq!(storage.value(BUCKET), Some("pictures"));
    assert_eq!(storage.value(SECRET_KEY), Some("S3CR3T-sentinel"));
    let secret = SecretVars {
        secret: text("secret-now"),
        previous: text("secret-before"),
        keyring_file: text("keyring.txt"),
    };
    assert_eq!(config.secret, secret);
    let export = &config.log_export;
    assert_ne!(*export, Settings::default());
    assert!(format!("{export:?}").contains("HEADLA_LOG_EXPORT_FILE"));
    assert_eq!(log_format(), text("json"));
    assert_eq!(log_filter(), text("headla=debug"));
    assert_eq!(revisions_keep(), text("7"));
    assert_eq!(max_limit(), text("25000"));
    assert_eq!(activity_retention_days(), text("30"));
    assert!(dev_mode());
    // The variables of `Config` (issues #1491, #1500 and #1317).
    assert_eq!(config.query_seconds, "45");
    assert_eq!(config.pwned_url, "https://pwned.example.com/range");
    assert!(config.pwned_url_given);
    assert_eq!(config.outbound_hosts, "*.example.com");
    assert_eq!(config.allowed_origins, "https://www.example.com");
    assert!(format!("{config:?}").contains("https://www.example.com"));
    assert_eq!(config.trusted_proxies, "10.0.0.0/8");
    assert_eq!(config.proxy_header, "forwarded");
    assert_eq!(config.allow_plaintext, "redis");
    assert_eq!(
        (&*config.rate_limit, &*config.rate_limit_writes),
        ("61", "13")
    );
    assert!(config.demo && !config.workers && !config.demo_public);
    assert_eq!(config.mail, Mode::Smtp);
    assert_eq!(config.pg_schema, text("shop"));
    assert_eq!(config.cache_prefix, "headla:shop:");
    assert_eq!(config.database_url, "postgres://u@db.example.com/h");
    assert_eq!(config.redis_url, "redis://cache.example.com");
    assert_eq!(config.public_url, "https://cms.example.com");
    assert!(config.public_url_given && config.secret_warnings.is_empty());
    assert_eq!(config.mail_templates, Some("texts".into()));
    assert_eq!(config.demo_password, text("one for all"));
    let files = [&config.database_ca_file, &config.tls_cert, &config.tls_key];
    assert_eq!(
        files,
        [&text("ca.pem"), &text("cert.pem"), &text("key.pem")]
    );
    checks_a_check_run_in_the_same_environment();
}

/// A check run has a place, a mail folder and an address of its own, whatever the environment names; the rest is the environment's.
fn checks_a_check_run_in_the_same_environment() {
    let check = super::Config::for_check(7, "main", false).unwrap();
    assert_eq!(check.pg_schema, text("headla_check_main_7"));
    assert_eq!(check.cache_prefix, "headla:check:main:7:");
    assert!(!check.demo && !check.public_url_given);
    assert!(matches!(check.mail, Mode::Log(_)), "{:?}", check.mail);
    assert_eq!(check.mail_templates, None);
    assert_eq!(check.public_url, crate::config::DEFAULT_PUBLIC_URL);
    assert_eq!(check.query_seconds, "45");
}

fn checks_that_a_blank_value_is_not_set() {
    let config = super::Config::from_env().unwrap();
    // A blank secret without a `_FILE` form gets its default too (issue #1785).
    assert_eq!(config.database_url, headla_db::DEFAULT_DATABASE_URL);
    assert_eq!(config.redis_url, headla_cache::DEFAULT_REDIS_URL);
    assert_eq!(config.secret, SecretVars::default());
    assert_eq!(config.public_url, crate::config::DEFAULT_PUBLIC_URL);
    assert!(!config.public_url_given);
    assert_eq!(config.mail_templates, None);
    for value in [
        config.database_ca_file,
        config.demo_password,
        config.tls_cert,
        config.tls_key,
    ] {
        assert_eq!(value, None);
    }
}

/// A list of websites that is not text stops the start: read as "not set", it would allow every website (issue #1500). So does an address
/// that is not text: read as "not set", another address than the operator's would be used (issue #1317).
fn checks_with_garbled_variables() {
    let config = super::Config::from_env().unwrap();
    // The message shows what stands there, with a sign for the part that is not text.
    assert_eq!(config.allowed_origins, "https://www.example.com\u{FFFD}");
    let Err(why) = crate::edge::origins_from(&config.allowed_origins) else {
        panic!("{:?} was taken", config.allowed_origins);
    };
    assert!(why.contains("HEADLA_ALLOWED_ORIGINS"), "{why}");
    assert!(crate::edge::proxies_from("", &config.proxy_header).is_err());
    assert!(crate::edge::hosts_from(&config.outbound_hosts).is_err());
    assert!(config.public_url_given);
    for address in [config.public_url, pwned_url()] {
        assert!(web_address_fault(&address).is_some(), "{address}");
    }
}

/// Run the test `name` again in a child process, its environment changed by `change`.
pub(super) fn child(name: &str, mode: &str, change: impl FnOnce(&mut std::process::Command)) {
    let Ok(me) = std::env::current_exe() else {
        panic!("the test binary has a path");
    };
    let mut command = std::process::Command::new(me);
    command
        .args([name, "--exact", "--test-threads=1"])
        .env(CHILD, mode);
    change(&mut command);
    let Ok(out) = command.output() else {
        panic!("the test binary runs again");
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{mode}: {stdout}\n{stderr}");
    // The child ran this one test (a filter that matched nothing would pass as well).
    assert!(stdout.contains("1 passed"), "{mode}: {stdout}");
}

#[test]
fn the_variables_are_read_from_the_environment() {
    // Read without `var`, so a broken `var` cannot start children without end.
    match std::env::var(CHILD).as_deref() {
        Ok("set") => checks_with_every_variable_set(),
        Ok("blank") => checks_that_a_blank_value_is_not_set(),
        Ok("off") => {
            assert!(!dev_mode(), "HEADLA_DEV=0 is not the development switch");
            // A blank address is no address: the public service is asked (issue #1715).
            assert_eq!(pwned_url(), crate::pwned::DEFAULT_URL);
            assert_eq!(own_pwned_url(), None);
        }
        Ok("garbled") => checks_with_garbled_variables(),
        _ => {
            child(NAME, "set", |c| {
                c.envs(SET.iter().copied());
            });
            child(NAME, "blank", |c| {
                c.envs(BLANK.iter().copied());
            });
            child(NAME, "off", |c| {
                c.env("HEADLA_DEV", "0").env("HEADLA_PWNED_URL", " ");
            });
            #[cfg(unix)]
            child(NAME, "garbled", |c| {
                use std::os::unix::ffi::OsStrExt;
                let garbled = std::ffi::OsStr::from_bytes(b"https://www.example.com\xff");
                for name in [
                    "HEADLA_ALLOWED_ORIGINS",
                    "HEADLA_OUTBOUND_HOSTS",
                    "HEADLA_PROXY_HEADER",
                    "HEADLA_PUBLIC_URL",
                    "HEADLA_PWNED_URL",
                ] {
                    c.env(name, garbled);
                }
            });
        }
    }
}
