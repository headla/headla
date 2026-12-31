//! Tests of the name of a kept file (issue #1494): it ends with an ending of the type its bytes have, when it is changed and when it is saved. A
//! file of its own: the closest tests, in `serve_tests.rs`, whose store and `with_file` these use, have no room under 300 lines.

use super::*;

/// What the item of file 1 says, written the way a project could before the rule.
async fn said(s: &Services, fields: serde_json::Value) {
    let system = Caller::system(None);
    let changed = s
        .items
        .update(COLLECTION, Key::from(1_i64), &fields, &system);
    changed.await.unwrap();
}

/// The name file 1 has after a change to `name`.
async fn renamed(s: &Services, name: &str) -> String {
    let body = json!({ "filename": name });
    let changed = s.files.update(1, &body, &Caller::system(None)).await;
    changed.unwrap()["filename"].as_str().unwrap().to_string()
}

/// The name file 1 is saved under, transformed with `t`.
async fn saved(s: &Services, t: Option<Transform>) -> String {
    let served = s
        .files
        .serve(1, t, true, &Caller::system(None), |_| false)
        .await;
    served.unwrap().filename
}

#[tokio::test]
async fn a_changed_name_gets_an_ending_of_the_type_the_bytes_have() {
    let (s, store) = with_file(Counted::default(), png(4, 2)).await;
    // The bytes decide, not what the item says.
    said(&s, json!({"type": "text/plain"})).await;
    assert_eq!(renamed(&s, "../x.exe").await, "x.exe.png");
    assert_eq!(renamed(&s, " photo.PNG ").await, "photo.PNG");
    // Bytes that are gone, or that tell nothing at their start: the type found at the upload.
    store.put("key1", vec![0, 1, 2, 0xFF]).await.unwrap();
    assert_eq!(renamed(&s, "x.exe").await, "x.exe.txt");
    store.forget("key1").await.unwrap();
    assert_eq!(renamed(&s, "y.exe").await, "y.exe.txt");
    // A draft that goes live has no store to read, so it goes by that type; an item of another collection stays as it was sent.
    for (coll, wanted) in [(COLLECTION, "z.exe.txt"), ("articles", "z.exe")] {
        let sent = json!({"filename": "z.exe"});
        let of = (coll, Key::from(1_i64));
        let live = crate::files::with_fitting_name(&s.items, of, sent).await;
        assert_eq!(live.unwrap()["filename"], wanted, "{coll}");
    }
    // A store that does not answer stops no change: the name goes by that type too, and what was sent with it is saved (issue #1626).
    let failing = Counted {
        size_fails: true,
        ..Counted::default()
    };
    let (s, store) = with_file(failing, png(4, 2)).await;
    store.copies.store(1, Ordering::SeqCst);
    said(&s, json!({"type": "text/plain"})).await;
    let body = json!({"filename": "x.exe", "title": "New"});
    let changed = s.files.update(1, &body, &Caller::system(None)).await;
    let changed = changed.unwrap();
    assert_eq!(
        (&changed["filename"], &changed["title"]),
        (&json!("x.exe.txt"), &json!("New"))
    );
}

#[tokio::test]
async fn a_file_kept_before_the_rule_is_saved_under_a_name_that_fits_what_is_sent() {
    let (s, store) = with_file(Counted::default(), png(4, 2)).await;
    said(
        &s,
        json!({"filename": "holiday.html", "type": "image/jpeg"}),
    )
    .await;
    assert_eq!(saved(&s, None).await, "holiday.html.png");
    said(&s, json!({"filename": "holiday.png"})).await;
    assert_eq!(saved(&s, None).await, "holiday.png");
    let webp = asked(&[("format", "webp")]);
    assert_eq!(
        saved(&s, webp).await,
        "holiday.png.webp",
        "the copy is a WebP"
    );
    store.put("key1", vec![0, 1, 2, 0xFF]).await.unwrap();
    said(&s, json!({"filename": "holiday.jpg"})).await;
    assert_eq!(
        saved(&s, None).await,
        "holiday.jpg",
        "the type found at the upload"
    );
}

#[tokio::test]
async fn a_caller_who_may_not_change_files_is_refused_before_the_bytes_are_read() {
    let (s, store) = with_file(Counted::default(), png(4, 2)).await;
    let body = json!({"filename": "x.exe"});
    let refused = s.files.update(1, &body, &Caller::anon()).await;
    assert!(matches!(refused, Err(ApiError::Forbidden)), "{refused:?}");
    assert_eq!(store.reads.load(Ordering::SeqCst), 0);
    let missing = s.files.update(2, &body, &Caller::system(None)).await;
    assert!(matches!(missing, Err(ApiError::NotFound(_))), "{missing:?}");
}

/// A key that the database could not have made is no address of bytes: the store is not even asked for it.
#[tokio::test]
async fn a_store_is_never_asked_for_a_key_that_is_not_valid() {
    let s = with_key(Arc::new(Counted::default()), "../key1");
    let served = s
        .files
        .serve(1, None, false, &Caller::system(None), |_| false)
        .await;
    assert!(matches!(served, Err(ApiError::NotFound(_))), "{served:?}");
}
