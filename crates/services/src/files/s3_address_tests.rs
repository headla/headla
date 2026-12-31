//! Tests of what the S3-compatible driver makes of its settings: the address of the store, the names it refuses and what is printed. No
//! request is sent; the requests are tested in `s3_tests.rs`, where these tests stood before.

use super::tests::settings;
use super::*;

#[test]
fn a_store_of_aws_is_addressed_by_host_and_any_other_by_path() {
    let aws = S3::new(&settings("https://s3.eu-central-1.amazonaws.com", "s")).unwrap();
    assert_eq!(
        aws.address("k1"),
        (
            "https://headla-files.s3.eu-central-1.amazonaws.com/k1".to_string(),
            "headla-files.s3.eu-central-1.amazonaws.com".to_string(),
            "/k1".to_string()
        )
    );
    let minio = S3::new(&settings("http://127.0.0.1:9000/", "s")).unwrap();
    assert_eq!(
        minio.address("k1"),
        (
            "http://127.0.0.1:9000/headla-files/k1".to_string(),
            "127.0.0.1:9000".to_string(),
            "/headla-files/k1".to_string()
        )
    );
    for bad in [
        "",
        "s3.example.com",
        "ftp://s3.example.com",
        "https://",
        "https://a/b",
        "https://u:p@a",
        "https://a?x=1",
    ] {
        assert!(S3::new(&settings(bad, "s")).is_err(), "{bad:?}");
    }
    // An endpoint with a user part is refused, and the refusal (written to the start log) never carries the key or the password.
    for with_user in [
        "https://AKIA-sentinel:pw-S3CR3T@s3.example.com",
        "ftp://AKIA-sentinel:pw-S3CR3T@s3.example.com",
        "AKIA-sentinel:pw-S3CR3T@s3.example.com",
        "https://s3.example.com/?key=AKIA-sentinel&pw=pw-S3CR3T",
    ] {
        let why = S3::new(&settings(with_user, "s")).err().unwrap_or_default();
        assert!(!why.is_empty(), "{with_user:?} is refused");
        assert!(
            !why.contains("pw-S3CR3T") && !why.contains("AKIA-sentinel"),
            "{why}"
        );
    }
}

#[test]
fn a_bucket_with_dots_is_addressed_by_path_and_a_name_a_host_cannot_carry_is_refused() {
    let named = |bucket: &str, endpoint: &str| {
        S3::new(&S3Settings {
            bucket: bucket.into(),
            ..settings(endpoint, "s")
        })
    };
    // `my.files.s3.<region>.amazonaws.com` is not covered by the certificate of `*.s3.<region>.amazonaws.com`.
    let dotted = named("my.files", "https://s3.eu-central-1.amazonaws.com").unwrap();
    assert_eq!(
        dotted.address("k1"),
        (
            "https://s3.eu-central-1.amazonaws.com/my.files/k1".to_string(),
            "s3.eu-central-1.amazonaws.com".to_string(),
            "/my.files/k1".to_string()
        )
    );
    for good in ["abc", "my-files-2", "a.b-c.d1", &"a".repeat(63)] {
        assert!(named(good, "http://127.0.0.1:9000").is_ok(), "{good:?}");
    }
    for bad in [
        "",
        "ab",
        "My-Files",
        "my_files",
        "-files",
        "files-",
        "my..files",
        "my.-files",
        "my-.files",
        ".files",
        "files.",
        "my files",
        "my/files",
        "192.168.1.1",
        &"a".repeat(64),
    ] {
        let why = named(bad, "http://127.0.0.1:9000")
            .err()
            .unwrap_or_default();
        assert!(why.contains("bucket"), "{bad:?}: {why}");
    }
}

#[test]
fn the_settings_print_without_the_secret() {
    let shown = format!(
        "{:?}",
        settings("https://s3.example.com", "S3CR3T-sentinel")
    );
    assert!(
        !shown.contains("S3CR3T-sentinel") && shown.contains("s3.example.com"),
        "{shown}"
    );
}
