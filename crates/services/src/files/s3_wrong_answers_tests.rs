//! Tests of the S3-compatible driver against a store that answers something else than was asked (issue #1838): nothing of such an answer is
//! used. The closest tests are in `s3_tests.rs`, which would pass 300 lines with these.

use super::tests::settings;
use super::*;
use crate::files::tests::uploads_allowed;
use crate::testing::logs::{capture_lines, names};
use headla_testkit::s3_server::{FakeS3, SECRET_KEY};
use std::sync::Arc;

#[tokio::test]
async fn a_part_that_starts_elsewhere_is_an_error_and_never_bytes_of_the_file() {
    let fake = FakeS3::start().await.unwrap();
    let s3 = S3::new(&settings(fake.base(), SECRET_KEY)).unwrap();
    fake.insert("headla/k1", b"hello", 0);
    let read = s3.read_range("k1", 1, 3).await.unwrap();
    assert_eq!(read, Some(b"ell".to_vec()));
    fake.answer_ranges_from_the_start();
    for start in [1, 4] {
        let read = s3.read_range("k1", start, 3).await;
        assert!(read.is_err(), "from {start}: {read:?}");
    }
    // The first bytes are the ones asked for here.
    let read = s3.read_range("k1", 0, 3).await.unwrap();
    assert_eq!(read, Some(b"hel".to_vec()));
    // A part that is sent as the whole object (200) would be cut a second time.
    fake.call_parts_whole();
    assert!(s3.read_range("k1", 0, 3).await.is_err());
}

#[test]
fn a_part_starts_where_its_content_range_says() {
    let start = |range: &str| {
        let mut headers = headla_net::HeaderMap::new();
        headers.insert("content-range", range.parse().unwrap());
        part_start(&headers)
    };
    assert_eq!(start("bytes 5-9/20"), Some(5));
    assert_eq!(start("bytes 5-9/*"), Some(5));
    for wrong in ["", "5-9/20", "bytes */20", "bytes x-9/20", "items 5-9/20"] {
        assert_eq!(start(wrong), None, "{wrong}");
    }
    assert_eq!(part_start(&headla_net::HeaderMap::new()), None);
}

#[tokio::test]
async fn a_name_that_headla_never_writes_is_no_copy_and_stays() {
    let fake = FakeS3::start().await.unwrap();
    let s3 = S3::new(&settings(fake.base(), SECRET_KEY)).unwrap();
    let foreign = ["headla/a./../b", "headla/a.w 10", "headla/a.w10/photo"];
    for key in ["headla/a", "headla/a.w10", "headla/b"]
        .iter()
        .chain(&foreign)
    {
        fake.insert(key, b"x", 7200);
    }
    assert_eq!(s3.copies("a").await.unwrap(), 1);
    fake.take_requests();
    s3.forget("a").await.unwrap();
    let asked = ["GET ", "DELETE headla/a.w10", "DELETE headla/a", "GET "];
    assert_eq!(fake.take_requests(), asked);
    let left: Vec<String> = fake.keys();
    assert_eq!(left, [foreign[0], foreign[1], foreign[2], "headla/b"]);
}

/// Closest test: `a_name_that_headla_never_writes_is_no_copy_and_stays`, whose store changes only by what it is asked; here a resize that
/// was at work when the file was forgotten keeps its copy after the first listing (issue #1839).
#[tokio::test]
async fn a_copy_written_while_its_file_is_forgotten_is_forgotten_too() {
    let fake = FakeS3::start().await.unwrap();
    let s3 = S3::new(&settings(fake.base(), SECRET_KEY)).unwrap();
    for key in ["headla/a", "headla/a.w10", "headla/b"] {
        fake.insert(key, b"x", 0);
    }
    fake.write_after_delete("headla/a", "headla/a.w20");
    s3.forget("a").await.unwrap();
    assert_eq!(fake.keys(), ["headla/b"]);
}

/// Closest test: `an_object_gone_before_its_read_is_none_and_a_whole_answer_to_a_range_is_cut` (`s3_tests.rs`), whose store always gives a
/// length and which has no room for these cases under 300 lines (issue #1839).
#[tokio::test]
async fn an_answer_without_a_length_is_read_up_to_the_limit_and_a_whole_read_of_it_is_logged() {
    let fake = FakeS3::start().await.unwrap();
    let mut s3 = S3::new(&settings(fake.base(), SECRET_KEY)).unwrap();
    fake.insert("headla/k1", b"hello", 0);
    let (logged, _guard) = capture_lines();
    let told = || {
        let lines = std::mem::take(&mut *logged.lock().unwrap());
        lines.iter().filter(|l| l.contains("no length")).count()
    };
    let hello = Some(b"hello".to_vec());
    assert_eq!(s3.get("k1", 5).await.unwrap(), hello);
    assert_eq!(told(), 0, "the store gave a length");
    fake.send_no_lengths();
    assert_eq!(s3.get("k1", 5).await.unwrap(), hello);
    assert_eq!(told(), 1, "{:?}", names(&logged));
    assert!(s3.get("k1", 4).await.is_err(), "longer than the limit");
    told();
    // First a store that sends the part, then one that ignores `Range`.
    for _ in 0..2 {
        for (start, len, wanted) in [(1, 3, "ell"), (3, 10, "lo"), (5, 3, "")] {
            let read = s3.read_range("k1", start, len).await.unwrap();
            assert_eq!(read, Some(wanted.into()), "{len} from {start}");
        }
        fake.ignore_ranges();
    }
    s3.most_whole = 4;
    let read = s3.read_range("k1", 1, 3).await.unwrap();
    assert_eq!(read, Some(b"ell".to_vec()), "it ends at the limit");
    assert!(s3.read_range("k1", 1, 4).await.is_err(), "past the limit");
    assert_eq!(told(), 0, "a part is read many times for one file");
}

/// Closest test: `a_store_whose_pages_go_round_is_an_error_and_nothing_is_forgotten` (`s3_tests.rs`), whose listings are far past the limit
/// and which has no room for these cases under 300 lines; here a listing ends exactly at the limit, and one key after it (issue #1848).
#[tokio::test]
async fn a_listing_is_whole_up_to_its_last_page_and_its_last_key_and_an_error_after_them() {
    let fake = FakeS3::start().await.unwrap();
    let s3 = S3::new(&settings(fake.base(), SECRET_KEY)).unwrap();
    let copy = |n: usize| fake.insert(&format!("headla/a.w{n}"), b"x", 0);
    fake.page_size(1);
    (0..10).for_each(copy);
    assert_eq!(s3.copies("a").await.unwrap(), 10, "10 pages");
    copy(10);
    assert!(s3.copies("a").await.is_err(), "11 pages");
    // A store that sends far larger pages than the S3 API has.
    fake.page_size(20_000);
    (11..10_000).for_each(copy);
    assert_eq!(s3.copies("a").await.unwrap(), 10_000);
    copy(10_000);
    let kept = fake.keys();
    assert!(s3.forget("a").await.is_err(), "one key too many");
    assert_eq!(fake.keys(), kept, "nothing is deleted");
}

/// Closest test: `a_listing_is_whole_up_to_its_last_page_and_its_last_key_and_an_error_after_them`, whose names are short; its keys would
/// add to the text that is counted to the byte here (issue #1848).
#[tokio::test]
async fn a_listing_of_long_names_ends_at_the_most_text_it_may_hold() {
    // 10 pages of 256 KiB: a short name, the token that gives it again, and a long name on the second page.
    let most = 10 * 256 * 1024;
    let long = most - "headla/a.w1".len() - "after=headla/a.w1".len() - "headla/a.w2".len();
    for (more, fits) in [(0, true), (1, false)] {
        let fake = FakeS3::start().await.unwrap();
        let s3 = S3::new(&settings(fake.base(), SECRET_KEY)).unwrap();
        fake.page_size(1);
        fake.insert("headla/a.w1", b"x", 0);
        fake.insert(&format!("headla/a.w2{}", "k".repeat(long + more)), b"x", 0);
        // The long name is none that Headla writes, so it is no copy, but it was held in memory.
        assert_eq!(s3.copies("a").await.ok(), fits.then_some(1), "{more} more");
        assert_eq!(s3.forget("a").await.is_ok(), fits, "{more} more");
        assert_eq!(fake.keys().len(), if fits { 1 } else { 2 }, "{more} more");
    }
}

/// The services of a project whose files are in `fake`, with its marker there.
async fn claimed(fake: &FakeS3) -> crate::Services {
    let store = Arc::new(S3::new(&settings(fake.base(), SECRET_KEY)).unwrap());
    let (s, _) = crate::testing::services(uploads_allowed());
    let s = s.with_files(store, headla_core::files::Limits::default());
    s.files.owner().claim().await.unwrap();
    s
}

/// Closest test: `a_store_whose_pages_go_round_is_an_error_and_nothing_is_forgotten` (`s3_tests.rs`), whose store cannot list the copies of
/// a file either, so no file could be removed there; here only the list of all keys fails, after it named a file (issue #1985).
#[tokio::test]
async fn a_list_of_all_keys_that_fails_after_its_first_page_removes_none_of_the_files_it_named() {
    let fake = FakeS3::start().await.unwrap();
    let s = claimed(&fake).await;
    let orphan = "0190a5b2-7c3d-7e4f-8a9b-0c1d2e3f4a51";
    fake.insert(&format!("headla/{orphan}"), b"x", 7200);
    // The fake store writes this name as it is, so the last page cannot be read.
    fake.insert("headla/z<Contents", b"x", 7200);
    let all = fake.keys();
    assert!(all[0].ends_with(orphan), "on the first page: {all:?}");
    fake.page_size(1);
    fake.take_requests();
    assert!(s.files.sweep(Duration::ZERO).await.is_err());
    let asked = fake.take_requests();
    let pages = asked.iter().filter(|r| *r == "GET ").count();
    assert_eq!(pages, all.len(), "it failed on the last page: {asked:?}");
    assert_eq!(fake.keys(), all);
    // The store would have removed the file.
    s.files.storage.forget(orphan).await.unwrap();
    assert_eq!(fake.keys(), all[1..]);
}

/// Closest test: `a_sweep_removes_nothing_without_the_marker_of_its_project` (`owner_tests.rs`), whose store forgets every key it is asked to;
/// here one file has more pages of copies than a listing may have, which stays so every night (issue #1985).
#[tokio::test]
async fn a_file_that_cannot_be_forgotten_is_named_and_the_sweep_goes_on_with_the_others() {
    let fake = FakeS3::start().await.unwrap();
    let s = claimed(&fake).await;
    // The database writes the name of a file in small letters.
    let foreign = "headla/0190A5B2-7C3D-7E4F-8A9B-0C1D2E3F4A5B";
    fake.insert(foreign, b"x", 7200);
    let others = fake.keys();
    let file = |n: usize| format!("0190a5b2-7c3d-7e4f-8a9b-0c1d2e3f4a5{n}");
    for n in 1..=3 {
        fake.insert(&format!("headla/{}", file(n)), b"x", 7200);
    }
    for n in 10..21 {
        fake.insert(&format!("headla/{}.w{n}", file(2)), b"x", 7200);
    }
    // Old bytes with a copy made just now: they wait for the next night.
    fake.insert(&format!("headla/{}", file(4)), b"x", 7200);
    fake.insert(&format!("headla/{}.w10", file(4)), b"x", 0);
    // Pages of one key, so the 11 copies are a page too many.
    fake.page_size(1);
    let (logged, _guard) = capture_lines();
    let grace = Duration::from_secs(3600);
    let why = s.files.sweep(grace).await.unwrap_err();
    let told = "2 removed, 1 not removed";
    assert!(why.to_string().contains(told), "{why}");
    let lines = names(&logged);
    let named = |n| lines.iter().any(|l| l.contains(&file(n)));
    assert_eq!(
        [1, 2, 3, 4].map(named),
        [false, true, false, false],
        "{lines:?}"
    );
    let left = fake.keys();
    let of_two = left.iter().filter(|k| k.contains(&file(2))).count();
    assert_eq!((of_two, left.len()), (12, 14 + others.len()), "{left:?}");
    // Once its copies can be listed, it goes too.
    fake.page_size(1000);
    assert_eq!(s.files.sweep(Duration::ZERO).await, Ok(2));
    assert_eq!(fake.keys(), others);
}
