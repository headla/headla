//! Tests of the choice of the driver: which one the variables pick, what is refused at start and what is never printed. The closest tests,
//! `local_tests.rs` and `s3_tests.rs`, test each driver once it is built; these test the choice that builds them, so they are a file of
//! their own.

use super::*;
use crate::files::drivers::s3::{ACCESS_KEY, BUCKET, ENDPOINT, PREFIX, REGION, SECRET_KEY};
use crate::files::s3::prefix_of;
use headla_core::transport::Allowed;

fn read(pairs: &[(&str, &str)]) -> StorageChoice {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let read = |name: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    StorageChoice::collect(read, read)
}

fn s3(endpoint: &str) -> StorageChoice {
    read(&[
        (DRIVER, "s3"),
        (ENDPOINT, endpoint),
        (BUCKET, "pictures"),
        (ACCESS_KEY, "key-id"),
        (SECRET_KEY, "S3CR3T-sentinel"),
    ])
}

fn none() -> Given {
    Given::default()
}

#[tokio::test]
async fn with_nothing_set_the_files_go_to_the_local_disk_in_the_folder_named() {
    assert_eq!(read(&[]).driver(), "local");
    let folder =
        std::env::temp_dir().join(format!("headla-choice-{}", uuid::Uuid::new_v4().simple()));
    let folder_text = folder.to_string_lossy().into_owned();
    let build = || {
        read(&[("HEADLA_FILES_DIR", &folder_text)])
            .build(&none())
            .unwrap()
    };
    let chosen = build();
    assert_eq!(chosen.warning, None);
    assert_eq!(format!("{chosen:?}"), "Built { warning: None, .. }");
    chosen.storage.put("k1", b"x".to_vec()).await.unwrap();
    assert!(folder.join("k1").is_file());
    // Issue #1497: the folder the driver made is private, and one that is open to other accounts is named with its rights.
    assert_eq!(build().warning, None);
    #[cfg(unix)]
    for (mode, shown) in [(0o755, "0755"), (0o710, "0710"), (0o701, "0701")] {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
        let warning = build().warning.unwrap_or_default();
        assert!(
            warning.contains("HEADLA_FILES_DIR")
                && warning.contains(&folder_text)
                && warning.contains(&format!("({shown})")),
            "{shown}: {warning}"
        );
        let now = std::fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(now & 0o777, mode, "the folder keeps its rights");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn s3_needs_its_settings_and_an_unknown_driver_is_refused_by_name() {
    let built = s3("https://s3.eu-central-1.amazonaws.com").build(&none());
    assert!(built.is_ok_and(|b| b.warning.is_none()));
    let no_bucket = read(&[
        (DRIVER, "s3"),
        (ENDPOINT, "https://s3.example.com"),
        (ACCESS_KEY, "key-id"),
        (SECRET_KEY, "secret"),
    ]);
    let why = no_bucket.build(&none()).err().unwrap_or_default();
    assert!(why.contains(BUCKET) && !why.contains("secret"), "{why}");
    let bad = s3("s3.example.com")
        .build(&none())
        .err()
        .unwrap_or_default();
    assert!(bad.contains(ENDPOINT), "{bad}");
    // Issue #1237: `€` fills bytes 6 to 8, so byte 7 is inside a character: refused with the endpoint message, not a panic.
    let odd = s3("http:/€x").build(&none()).err().unwrap_or_default();
    assert!(odd.contains(ENDPOINT) && odd.contains("http://"), "{odd}");
    let why = read(&[(DRIVER, "ftp")])
        .build(&none())
        .err()
        .unwrap_or_default();
    assert!(
        why.contains("\"ftp\"") && why.contains("local, s3"),
        "{why}"
    );
    // Issue #1863: a prefix of its own for each project; a `/` ends it, so `shop` never holds the objects of `shop-2`.
    let named = |prefix| s3("https://a.example.com").with(PREFIX, prefix);
    for (good, told) in [
        ("shop", "shop/"),
        ("shop/", "shop/"),
        ("a/b.c-d_E/", "a/b.c-d_E/"),
    ] {
        assert!(named(good).build(&none()).is_ok(), "{good}");
        assert_eq!(prefix_of(good).as_deref(), Ok(told));
    }
    let long = "a".repeat(201);
    for bad in [
        "/", "/shop", "a//b", "shop//", "..", "a/../b", ".", "a b", "a?b", "é", &long,
    ] {
        let why = named(bad).build(&none()).err().unwrap_or_default();
        assert!(why.starts_with("HEADLA_FILES_S3_PREFIX: "), "{bad}: {why}");
    }
    assert!(prefix_of(&long[1..]).is_ok() && prefix_of("").is_err());
    // Issue #1502: the two keys are asked of the reader of secrets, every other variable of the plain one.
    let from = |reader: &'static str| move |_: &str| Some(reader.to_string());
    let choice = StorageChoice::collect(from("plain"), from("secret"));
    for (name, reader) in [
        (ACCESS_KEY, "secret"),
        (SECRET_KEY, "secret"),
        (ENDPOINT, "plain"),
        (BUCKET, "plain"),
        (REGION, "plain"),
        (PREFIX, "plain"),
        ("HEADLA_FILES_DIR", "plain"),
    ] {
        assert_eq!(choice.value(name), Some(reader), "{name}");
    }
    assert_eq!(choice.driver(), "plain");
}

/// docs/connections.md: a plain `http://` store on another machine is refused unless `HEADLA_ALLOW_PLAINTEXT` names it.
#[test]
fn a_plain_http_store_on_another_machine_is_refused_unless_the_operator_names_it() {
    assert!(s3("http://127.0.0.1:9000")
        .build(&none())
        .is_ok_and(|b| b.warning.is_none()));
    let why = s3("http://minio.internal:9000")
        .build(&none())
        .err()
        .unwrap_or_default();
    assert!(
        why.contains("`files`") && why.contains("minio.internal"),
        "{why}"
    );
    for allowed in ["files", "minio.internal"] {
        let built = s3("http://minio.internal:9000").build(&Given {
            allowed: Allowed::parse(allowed),
            ..none()
        });
        let built = built.unwrap();
        let warning = built.warning.clone().unwrap_or_default();
        assert!(warning.contains(ENDPOINT), "{allowed}: {warning}");
        // The built driver prints its warning, and of the storage only that there is more.
        assert_eq!(
            format!("{built:?}"),
            format!("Built {{ warning: Some({warning:?}), .. }}")
        );
    }
}

#[test]
fn the_choice_prints_the_names_it_holds_never_a_value_and_takes_only_known_names() {
    let chosen = s3("https://s3.example.com");
    let shown = format!("{chosen:?}");
    assert!(
        !shown.contains("S3CR3T-sentinel") && shown.contains(SECRET_KEY) && shown.contains("s3"),
        "{shown}"
    );
    let changed = read(&[(DRIVER, "s3")])
        .with(ENDPOINT, "http://127.0.0.1:9")
        .with("HEADLA_SOMETHING_ELSE", "x");
    assert_eq!(changed.value(ENDPOINT), Some("http://127.0.0.1:9"));
    assert_eq!(changed.value("HEADLA_SOMETHING_ELSE"), None);
}

/// A new test: the closest, `with_nothing_set_the_files_go_to_the_local_disk_in_the_folder_named`, builds the local driver once; this
/// one builds the S3 driver twice against a fake store, under two limits, so it cannot share that setup.
#[tokio::test]
async fn a_file_kept_under_a_higher_limit_is_still_read_after_the_limit_is_lowered() {
    use headla_core::files::Limits;
    use headla_testkit::s3_server::{self as fake, FakeS3};
    let store = FakeS3::start().await.unwrap();
    let built = |max_bytes: u64| {
        let chosen = read(&[
            (DRIVER, "s3"),
            (ENDPOINT, store.base()),
            (BUCKET, fake::BUCKET),
            (ACCESS_KEY, fake::ACCESS_KEY),
            (SECRET_KEY, fake::SECRET_KEY),
        ]);
        let limits = Limits {
            max_bytes,
            ..Limits::default()
        };
        chosen.build(&Given { limits, ..none() })
    };
    // Larger than the lowered limit and than any resized copy Headla makes (some 64 MiB).
    let size = 65 * 1024 * 1024;
    let higher = built(100 * 1024 * 1024).unwrap();
    higher.storage.put("k1", vec![b'x'; size]).await.unwrap();
    let lowered = built(1024 * 1024).unwrap();
    let read_back = lowered.storage.get("k1", u64::MAX).await.unwrap();
    assert_eq!(read_back.map(|b| b.len()), Some(size));
    assert_eq!(lowered.storage.size("k1").await.unwrap(), Some(size as u64));
    assert_eq!(store.refused(), 0);
}
