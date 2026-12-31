//! The memory of the nightly sweep while an S3-compatible store lists far more names than usual (issue #1985), read from Linux as the most the
//! process held. A program of its own with one test: the closest test, in files_memory.rs, resizes photos, and each counts every byte of its
//! process.

mod common;

use common::uploads::s3_store;
use headla_core::files::Limits;
use headla_testkit::memory::Watch;
use headla_testkit::s3_server::{FakeS3, SECRET_KEY};
use headla_testkit::with_env;
use std::time::Duration;

/// How many pages the store lists, and the bytes of the long name on each: 240 MB in all.
const PAGES: usize = 60;
const LONG: usize = 4_000_000;

#[tokio::test]
async fn the_sweep_holds_one_page_of_the_names_a_store_lists_and_not_all_of_them() {
    with_env(true, |env| async move {
        let fake = FakeS3::start().await.unwrap();
        let store = s3_store(&fake, SECRET_KEY);
        let s = env.offline_services().with_files(store, Limits::default());
        s.files.owner().claim().await.unwrap();
        // Each page ends with a short name, since its last name stands in the address of the request for the next page.
        fake.page_size(2);
        for page in 0..PAGES {
            let long = format!("headla/{page:03}a{}", "k".repeat(LONG));
            fake.insert(&long, b"x", 7200);
            fake.insert(&format!("headla/{page:03}b"), b"x", 7200);
        }
        // It comes after the other names, so the pages stay as they are.
        let orphan = "headla/f190a5b2-7c3d-7e4f-8a9b-0c1d2e3f4a5b";
        fake.insert(orphan, b"x", 7200);
        let watch = Watch::start();
        assert_eq!(s.files.sweep(Duration::ZERO).await, Ok(1));
        if let Some(took) = watch.took() {
            println!("the sweep took {took} MB");
            assert!(took < 100, "{took} MB");
        }
        let kept = fake.keys();
        assert!(!kept.iter().any(|k| k == orphan));
        assert_eq!(kept.len(), 2 * PAGES + 1, "names that no file has stay");
    })
    .await;
}
