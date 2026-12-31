//! Tests of the S3-compatible driver against the fake store of the testkit, which checks the signature of every request as a real store does.
//! The closest tests, `local_tests.rs`, run the same cases on a folder of the local disk; a store over HTTP needs its own server, so the
//! cases are written again here and not shared.

use super::*;
use headla_testkit::s3_server::{FakeS3, ACCESS_KEY, BUCKET, REGION, SECRET_KEY};

pub(super) fn settings(endpoint: &str, secret: &str) -> S3Settings {
    S3Settings {
        endpoint: endpoint.into(),
        bucket: BUCKET.into(),
        prefix: "headla/".into(),
        region: REGION.into(),
        access_key: ACCESS_KEY.into(),
        secret_key: secret.into(),
        max_bytes: 1,
    }
}

async fn store() -> (FakeS3, S3) {
    let fake = FakeS3::start().await.unwrap();
    let s3 = S3::new(&settings(fake.base(), SECRET_KEY)).unwrap();
    (fake, s3)
}

#[tokio::test]
async fn a_file_is_kept_read_back_replaced_and_missing_ones_are_none() {
    let (fake, s3) = store().await;
    assert_eq!(s3.get("k1", u64::MAX).await.unwrap(), None);
    s3.put("k1", b"first".to_vec()).await.unwrap();
    assert_eq!(
        s3.get("k1", u64::MAX).await.unwrap(),
        Some(b"first".to_vec())
    );
    s3.put("k1", b"second".to_vec()).await.unwrap();
    fake.take_requests();
    assert_eq!(
        s3.get("k1", u64::MAX).await.unwrap(),
        Some(b"second".to_vec())
    );
    assert_eq!(fake.take_requests(), ["GET headla/k1"], "one request");
    // Every object Headla writes is kept under its own prefix, so the bucket can be shared with other software.
    assert_eq!(fake.keys(), ["headla/k1"]);
    for bad in ["../escape", "a/b", "..", ".hidden", ""] {
        assert!(s3.put(bad, b"x".to_vec()).await.is_err(), "{bad:?}");
        assert!(s3.get(bad, u64::MAX).await.is_err(), "{bad:?}");
        assert!(s3.forget(bad).await.is_err(), "{bad:?}");
    }
    assert_eq!(fake.keys(), ["headla/k1"]);
    // An object is read up to the size its own answer gives, whatever the upload limit is now (see `choice_tests.rs`).
    s3.put("big", vec![b'x'; 3 * 1024 * 1024]).await.unwrap();
    assert_eq!(
        s3.get("big", u64::MAX).await.unwrap().map(|b| b.len()),
        Some(3 * 1024 * 1024)
    );
    assert_eq!(fake.refused(), 0, "every signature was accepted");
}

/// Issue #1863: the marker of a project is written with a condition that the store checks, so of two projects one gets the place. A store that
/// does not know the condition still keeps the marker, and one that refuses the request is an error.
#[tokio::test]
async fn a_key_that_holds_bytes_is_not_written_a_second_time() {
    let (fake, s3) = store().await;
    crate::files::storage::tests::keeps_the_first(&s3).await;
    assert_eq!(fake.refused(), 0, "the condition is signed with the rest");
    let (fake, s3) = store().await;
    fake.refuse_conditions();
    assert!(s3.put_new("k1", b"first".to_vec()).await.unwrap());
    assert_eq!(
        s3.get("k1", u64::MAX).await.unwrap(),
        Some(b"first".to_vec())
    );
    let wrong = S3::new(&settings(fake.base(), "not-the-secret")).unwrap();
    assert!(wrong.put_new("k2", b"x".to_vec()).await.is_err());
}

#[tokio::test]
async fn a_part_of_an_object_is_read_with_a_signed_range() {
    let (fake, s3) = store().await;
    crate::files::storage::tests::reads_parts(&s3, "k1").await;
    assert_eq!(
        fake.refused(),
        0,
        "the Range header is signed as a real store checks it"
    );
}

// Closest test: `forgetting_a_key_takes_its_copies_over_every_page_and_nothing_else`, with a store that gives every page once; this
// store gives the same pages again and again, which must end with an error, not run for ever (issues #290 and #1235).
#[tokio::test]
async fn a_store_whose_pages_go_round_is_an_error_and_nothing_is_forgotten() {
    let (fake, s3) = store().await;
    fake.page_size(1);
    for key in ["a", "a.w10", "a.w20"] {
        s3.put(key, b"x".to_vec()).await.unwrap();
    }
    assert_eq!(s3.keys().await.map(|k| k.len()).ok(), Some(3));
    let kept = fake.keys();
    let limit = std::time::Duration::from_secs(20);
    // The page names itself, two pages name each other, three go round.
    for pages in 1..=3 {
        fake.circle_the_pages(pages);
        fake.take_requests();
        let listed = tokio::time::timeout(limit, s3.keys()).await;
        assert!(
            matches!(listed, Ok(Err(_))),
            "an error, not a list for ever"
        );
        // The first page, then each page of the circle once.
        assert_eq!(fake.take_requests(), vec!["GET "; pages + 1]);
        let forgotten = tokio::time::timeout(limit, s3.forget("a")).await;
        assert!(matches!(forgotten, Ok(Err(_))), "the copies are not found");
        assert_eq!(fake.keys(), kept, "a failed listing deletes nothing");
    }
    // Every page names one that never came before (issue #1848).
    fake.circle_the_pages(usize::MAX);
    fake.take_requests();
    let limit = std::time::Duration::from_secs(120);
    let copies = tokio::time::timeout(limit, s3.copies("a")).await;
    assert!(matches!(copies, Ok(Err(_))), "{copies:?}");
    assert_eq!(fake.take_requests(), ["GET "; 10]);
    let forgotten = tokio::time::timeout(limit, s3.forget("a")).await;
    assert!(matches!(forgotten, Ok(Err(_))), "{forgotten:?}");
    assert_eq!(fake.take_requests(), ["GET "; 10]);
    let listed = tokio::time::timeout(limit, s3.keys()).await;
    assert!(matches!(listed, Ok(Err(_))), "no end of the list of all");
    assert_eq!(fake.take_requests(), vec!["GET "; 2000]);
    assert_eq!(fake.keys(), kept, "a failed listing deletes nothing");
}

/// Closest test: `a_store_whose_pages_go_round_is_an_error_and_nothing_is_forgotten`, whose pages name only keys of the prefix asked for;
/// this store names every object of the bucket (issue #1838).
#[tokio::test]
async fn a_store_that_ignores_the_prefix_is_an_error_and_nothing_is_deleted() {
    let (fake, s3) = store().await;
    for key in ["headla/a", "headla/a.w10", "headla/b", "other/photo"] {
        fake.insert(key, b"x", 7200);
    }
    // One key a page: the key that does not belong stands on the last page for `keys`, and on the first one for the copies of a file.
    fake.page_size(1);
    fake.ignore_prefixes();
    let kept = fake.keys();
    assert!(s3.forget("a").await.is_err());
    assert!(s3.copies("a").await.is_err());
    assert!(s3.keys().await.is_err());
    assert_eq!(fake.keys(), kept, "every object is still there");
    let asked = fake.take_requests();
    assert!(asked.iter().all(|r| r == "GET "), "{asked:?}");
}

#[tokio::test]
async fn forgetting_a_key_takes_its_copies_over_every_page_and_nothing_else() {
    let (fake, s3) = store().await;
    fake.page_size(2);
    // Objects of other software in the same bucket: at its root, under another prefix and beside Headla's own.
    let foreign = [
        "abc",
        "abc.w40",
        "headla-abc.w10",
        "other/abc",
        "other/abc.w10",
    ];
    for key in foreign {
        fake.insert(key, b"not Headla's", 7200);
    }
    for key in ["abc", "abc.w10", "abc.w20", "abc.w30", "abcd", "ab"] {
        s3.put(key, key.as_bytes().to_vec()).await.unwrap();
    }
    let mut listed: Vec<String> = s3
        .keys()
        .await
        .unwrap()
        .into_iter()
        .map(|k| k.key)
        .collect();
    listed.sort();
    assert_eq!(
        listed,
        ["ab", "abc", "abc.w10", "abc.w20", "abc.w30", "abcd"]
    );
    assert_eq!(s3.copies("abc").await.unwrap(), 3, "over two pages");
    fake.take_requests();
    s3.forget("abc").await.unwrap();
    // The whole list first, then the copies, then the original (issue #1235), and a list of what was written meanwhile (issue #1839).
    let deleted = |key: &str| format!("DELETE headla/{key}");
    let mut wanted = vec!["GET ".to_string(); 2];
    wanted.extend(["abc.w10", "abc.w20", "abc.w30", "abc"].map(deleted));
    wanted.push("GET ".to_string());
    assert_eq!(fake.take_requests(), wanted);
    let left: Vec<String> = fake
        .keys()
        .into_iter()
        .filter(|k| k.starts_with("headla/"))
        .collect();
    assert_eq!(left, ["headla/ab", "headla/abcd"]);
    assert_eq!(
        fake.keys().len(),
        2 + foreign.len(),
        "no object of other software is touched"
    );
    s3.forget("abc").await.unwrap();
    let kept = s3.keys().await.unwrap();
    assert_eq!(kept.len(), 2);
    assert!(kept
        .iter()
        .all(|k| k.age < std::time::Duration::from_secs(60)));
    assert_eq!(fake.refused(), 0);
}

/// Extends no test: the closest, `forgetting_a_key_takes_its_copies_over_every_page_and_nothing_else`, lists a few short keys written
/// just now; this one needs a page of 1.3 MB and an object written an hour ago, put straight into the fake store.
#[tokio::test]
async fn a_page_of_more_than_a_mib_is_read_whole_and_the_age_of_a_key_is_counted_from_its_write() {
    let (fake, s3) = store().await;
    fake.page_size(5000);
    for n in 0..5000 {
        fake.insert(&format!("headla/{n:04}{}", "k".repeat(149)), b"x", 0);
    }
    fake.insert("headla/old", b"x", 3600);
    let kept = s3.keys().await.unwrap();
    assert_eq!(kept.len(), 5001);
    let old = kept
        .iter()
        .find(|k| k.key == "old")
        .map(|k| k.age.as_secs());
    assert!(
        old.is_some_and(|age| (3600..3660).contains(&age)),
        "{old:?}"
    );
}

/// Extends no test: `a_file_is_kept_read_back_replaced_and_missing_ones_are_none` and `a_part_of_an_object_is_read_with_a_signed_range`
/// run against a store that behaves; these answers (an object gone after its size was read, a whole object for a `Range`) need a fake
/// store set to give them, and the setting holds for the rest of its life.
#[tokio::test]
async fn an_object_gone_before_its_read_is_none_and_a_whole_answer_to_a_range_is_cut() {
    let (fake, s3) = store().await;
    fake.insert("headla/k1", b"hello", 0);
    fake.lose_on_get();
    assert_eq!(s3.get("k1", u64::MAX).await.unwrap(), None);
    let (fake, s3) = store().await;
    fake.insert("headla/k1", b"hello", 0);
    fake.ignore_ranges();
    assert_eq!(
        s3.read_range("k1", 1, 10).await.unwrap(),
        Some(b"ello".to_vec())
    );
    // The whole object is far longer than the part asked for (issue #1235).
    let large: Vec<u8> = (0..10_000_000_u32).map(|n| (n % 251) as u8).collect();
    fake.insert("headla/large", &large, 0);
    let read = s3.read_range("large", 5_000_000, 1000).await.unwrap();
    assert!(read.as_deref() == Some(&large[5_000_000..5_001_000]));
    // A part that ends past the end of the object, and two that start past it (issue #1838).
    let read = s3.read_range("large", 9_999_500, 1000).await.unwrap();
    assert!(read.as_deref() == Some(&large[9_999_500..]));
    for start in [10_000_000, u64::MAX] {
        let read = s3.read_range("large", start, 1000).await.unwrap();
        assert_eq!(read, Some(vec![]), "from {start}");
    }
    // A whole object is read for a part of it up to a limit: that of an upload, and never below the largest copy of a picture.
    let mut s3 = s3;
    assert_eq!(s3.most_whole, unkept::MOST_BYTES);
    s3.most_whole = 9_999_999;
    assert!(s3.read_range("large", 0, 1000).await.is_err());
    let raised = unkept::MOST_BYTES + 1;
    let raised = S3Settings {
        max_bytes: raised,
        ..settings(fake.base(), SECRET_KEY)
    };
    assert_eq!(S3::new(&raised).unwrap().most_whole, raised.max_bytes);
    assert_eq!(fake.refused(), 0);
}

#[tokio::test]
async fn a_wrong_secret_is_refused_by_the_store_and_says_nothing_of_why() {
    let fake = FakeS3::start().await.unwrap();
    let s3 = S3::new(&settings(fake.base(), "not-the-secret")).unwrap();
    let failures = [
        s3.put("k1", b"x".to_vec()).await.err(),
        s3.get("k1", u64::MAX).await.err(),
        s3.forget("k1").await.err(),
        s3.keys().await.err(),
    ];
    for failure in failures {
        let text = format!("{failure:?}");
        assert!(
            matches!(&failure, Some(ApiError::Internal(m)) if m == "the file store failed"),
            "{text}"
        );
        assert!(
            !text.contains("not-the-secret") && !text.contains("Signature"),
            "{text}"
        );
    }
    assert!(fake.refused() >= 4 && fake.keys().is_empty());
}
