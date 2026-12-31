//! Tests of the keys and of the driver in memory.

use super::*;
use std::time::Duration;

#[test]
fn only_plain_names_are_keys() {
    assert!(valid_key("3f2a9c1e-0b7d-4c55-9a1e-aa00bb11cc22"));
    assert!(valid_key("3f2a9c1e.w100-h50-cover-c-"));
    for bad in [
        "",
        ".hidden",
        "..",
        "../x",
        "a/b",
        "a\\b",
        "a b",
        "é",
        "a\0b",
        &"x".repeat(MOST_KEY + 1),
    ] {
        assert!(!valid_key(bad), "{bad:?}");
    }
}

#[tokio::test]
async fn bytes_are_kept_read_back_and_forgotten_with_their_copies() {
    let m = Memory::default();
    m.put("a", b"one".to_vec()).await.unwrap();
    m.put("a.w10", b"copy".to_vec()).await.unwrap();
    m.put("ab", b"other".to_vec()).await.unwrap();
    assert_eq!(m.get("a", u64::MAX).await.unwrap(), Some(b"one".to_vec()));
    let mut listed: Vec<String> = m.keys().await.unwrap().into_iter().map(|k| k.key).collect();
    listed.sort();
    assert_eq!(listed, ["a", "a.w10", "ab"], "every key, copies too");
    assert!(m
        .keys()
        .await
        .unwrap()
        .iter()
        .all(|k| k.age < Duration::from_secs(60)));
    assert_eq!(m.copies("a").await.unwrap(), 1);
    assert_eq!(m.copies("ab").await.unwrap(), 0);
    m.forget("a").await.unwrap();
    assert_eq!(m.get("a", u64::MAX).await.unwrap(), None);
    assert_eq!(m.get("a.w10", u64::MAX).await.unwrap(), None);
    assert_eq!(
        m.get("ab", u64::MAX).await.unwrap(),
        Some(b"other".to_vec()),
        "a key that only starts the same is not a copy"
    );
    assert!(m.put("../x", vec![]).await.is_err());
    let left: Vec<String> = m.keys().await.unwrap().into_iter().map(|k| k.key).collect();
    assert_eq!(left, ["ab"]);
}

/// Every driver (issue #289): the size of the ten bytes `0123456789` under `key` and parts of them; a key with no bytes has neither.
pub(crate) async fn reads_parts(store: &dyn Storage, key: &str) {
    assert_eq!(store.size("none").await.unwrap(), None);
    assert_eq!(store.read_range("none", 0, 1).await.unwrap(), None);
    store.put(key, b"0123456789".to_vec()).await.unwrap();
    assert_eq!(store.size(key).await.unwrap(), Some(10));
    // As many bytes as may be read, and one more than that (issue #1839).
    let whole = store.get(key, 10).await.unwrap();
    assert_eq!(whole, Some(b"0123456789".to_vec()));
    assert!(store.get(key, 9).await.is_err(), "more than asked for");
    assert_eq!(store.get("none", 0).await.unwrap(), None);
    let read = |start, len| store.read_range(key, start, len);
    let cases: [(u64, u64, &[u8], &str); 5] = [
        (3, 4, b"3456", "a part in the middle"),
        (8, 5, b"89", "fewer at the end"),
        (10, 5, b"", "none past the end"),
        (u64::MAX, u64::MAX, b"", "far past the end"),
        (0, 0, b"", "no bytes asked for"),
    ];
    for (start, len, wanted, what) in cases {
        assert_eq!(
            read(start, len).await.unwrap(),
            Some(wanted.to_vec()),
            "{what}"
        );
    }
}

/// Every driver (issue #1863): of several writers of one new key at the same time one is told that the bytes are its own, and they stay.
pub(crate) async fn keeps_the_first(store: &dyn Storage) {
    let write = |n: u8| store.put_new("m", vec![n; 40]);
    let told = tokio::join!(write(1), write(2), write(3), write(4));
    let told: Vec<bool> = [told.0, told.1, told.2, told.3]
        .into_iter()
        .map(|t| t.unwrap())
        .collect();
    assert_eq!(told.iter().filter(|t| **t).count(), 1, "{told:?}");
    let first = 1 + told.iter().position(|t| *t).unwrap() as u8;
    assert_eq!(
        store.get("m", u64::MAX).await.unwrap(),
        Some(vec![first; 40])
    );
    assert!(!store.put_new("m", b"later".to_vec()).await.unwrap());
    assert_eq!(
        store.get("m", u64::MAX).await.unwrap(),
        Some(vec![first; 40])
    );
    assert!(store.put_new("../m", vec![]).await.is_err());
}

#[tokio::test]
async fn the_first_bytes_of_a_new_key_stay() {
    keeps_the_first(&Memory::default()).await;
}

#[tokio::test]
async fn a_part_of_the_bytes_is_read_without_the_rest() {
    reads_parts(&Memory::default(), "a").await;
}
