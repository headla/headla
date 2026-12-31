//! The largest number of items of an answer (issue #1490). The closest test, `bad_parameters_are_refused` in `query_tests.rs`, holds the
//! default number of [`Query::parse`]; it cannot hold these: a number the server sets, the rows read for `limit=-1` and a list the server
//! has whole are not read from a query string.

use super::super::query::pairs;
use super::*;

fn max(n: &str) -> MaxLimit {
    MaxLimit::from_text(Some(n)).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn the_variable_is_a_whole_number_above_zero() {
    assert_eq!(MaxLimit::from_text(None), Ok(MaxLimit::of(10_000)));
    assert_eq!(MaxLimit::from_text(Some("  ")), Ok(MaxLimit::of(10_000)));
    assert_eq!(
        MaxLimit::from_text(Some(" 25000 ")),
        Ok(MaxLimit::of(25_000))
    );
    assert_eq!(MaxLimit::from_text(Some("1")), Ok(MaxLimit::of(1)));
    // A client is told the number that is in force.
    let told = [MaxLimit::default(), max("25000")].map(MaxLimit::entries);
    assert_eq!(told, [10_000, 25_000]);
    for bad in ["0", "-1", "many", "1.5", "99999999999999999999"] {
        let why = MaxLimit::from_text(Some(bad)).err().unwrap_or_default();
        assert!(
            why.contains("HEADLA_MAX_LIMIT") && why.contains(bad),
            "{why}"
        );
    }
}

#[test]
fn a_number_the_server_sets_replaces_the_largest_limit() {
    let read = |limit: &str, most: &str| {
        Query::parse_within(&pairs(&[("limit", limit)]), max(most)).map(|q| q.limit)
    };
    assert_eq!(read("5", "5"), Ok(5));
    assert_eq!(read("-1", "5"), Ok(-1));
    assert!(matches!(read("6", "5"), Err(ApiError::InvalidQuery(m)) if m.contains(" 5 items")));
    assert_eq!(read("20000", "20000"), Ok(20_000));
    // A page nobody gave a limit for holds the usual 100 items, or fewer when an answer holds fewer.
    let usual = |most: &str| Query::parse_within(&[], max(most)).map(|q| q.limit);
    assert_eq!((usual("5"), usual("20000")), (Ok(5), Ok(100)));
}

#[test]
fn every_item_is_read_with_one_more_and_refused_when_it_is_there() {
    let three = max("3");
    assert_eq!((three.rows(2), three.rows(0), three.rows(-1)), (2, 0, 4));
    let endless = max(&i64::MAX.to_string());
    assert_eq!(endless.rows(-1), i64::MAX.unsigned_abs());
    assert_eq!(three.whole(-1, vec![1, 2, 3]), Ok(vec![1, 2, 3]));
    let refused = three.whole(-1, vec![1, 2, 3, 4]);
    assert_eq!(refused.err(), three.check(4).err());
    assert!(three.check(4).is_err());
    // A number of rows the server itself asked for is not judged.
    assert_eq!(three.whole(0, vec![1, 2, 3, 4]), Ok(vec![1, 2, 3, 4]));
    assert_eq!(three.whole(4, vec![1, 2, 3, 4]), Ok(vec![1, 2, 3, 4]));
    assert_eq!(three.check_linked("tags", 3), Ok(()));
    let links = three.check_linked("tags", 4);
    assert!(
        matches!(&links, Err(ApiError::TooManyItems(m)) if m.contains("\"tags\"") && m.contains(" 3 items") && m.contains("/export/{collection}")),
        "{links:?}"
    );
}

#[test]
fn a_list_the_server_has_whole_is_paged_only_when_a_limit_is_given() {
    let read = |list: &[(&str, &str)], items: i32| {
        let q = Query::parse_within(&pairs(list), max("3"))?;
        q.page_of((1..=items).collect::<Vec<i32>>())
    };
    assert_eq!(read(&[], 3), Ok(vec![1, 2, 3]));
    assert_eq!(read(&[("limit", "2")], 5), Ok(vec![1, 2]));
    assert_eq!(read(&[("limit", "2"), ("page", "2")], 5), Ok(vec![3, 4]));
    assert_eq!(read(&[("limit", "3"), ("offset", "4")], 5), Ok(vec![5]));
    assert_eq!(read(&[("offset", "2")], 5), Ok(vec![3, 4, 5]));
    assert_eq!(read(&[("limit", "0")], 5), Ok(vec![]));
    // A page is a part of so many entries (issue #1633): without that number every page would be the whole list, and a client that
    // reads the pages until an empty one would never end.
    for list in [
        &[("page", "2")][..],
        &[("page", "0")],
        &[("page", "2"), ("offset", "1")],
        &[("page", "2"), ("limit", "-1")],
    ] {
        let paged = read(list, 3);
        assert!(
            matches!(&paged, Err(ApiError::InvalidQuery(m)) if m.contains("\"page\" needs a \"limit\"")),
            "{list:?}: {paged:?}"
        );
    }
    assert_eq!(read(&[("limit", "0"), ("page", "2")], 3), Ok(vec![]));
    let refused = read(&[], 4);
    assert!(
        matches!(refused, Err(ApiError::InvalidQuery(_))),
        "{refused:?}"
    );
    assert_eq!(read(&[("limit", "-1")], 4), refused);
    assert_eq!(read(&[("limit", "4")], 1), refused);
    // A list asked for by its order alone is whole too, however long the usual page is.
    let ordered = Query::sorted_by(&["-name".to_string()]);
    assert_eq!(ordered.sort, ["-name"]);
    assert_eq!(ordered.page_of(vec![0; 101]).map(|l| l.len()), Ok(101));
}

// Closest test: `every_item_is_read_with_one_more_and_refused_when_it_is_there`, which holds the number of a list; this is the one of all the
// items an answer writes (issue #1565), and the numbers of a batch of an export.
#[test]
fn an_answer_writes_ten_times_the_items_of_a_list_and_a_batch_counts_only_those() {
    let three = max("3");
    assert_eq!(three.check_in_all("author", 30), Ok(()));
    let refused = three.check_in_all("author", 31);
    assert!(
        matches!(&refused, Err(ApiError::TooManyItems(m)) if m.contains("\"author\"") && m.contains(" 30 items") && m.contains("/export/{collection}")),
        "{refused:?}"
    );
    let batch = three.of_a_batch();
    assert_eq!(batch.check_linked("tags", 30), Ok(()));
    assert!(batch.check_linked("tags", 31).is_err());
    assert_eq!(batch.check_in_all("tags", 30), Ok(()));
    assert_eq!(
        batch.check_in_all("tags", 31),
        three.check_in_all("tags", 31)
    );
    let endless = max(&i64::MAX.to_string());
    assert_eq!(endless.check_in_all("tags", usize::MAX), Ok(()));
}

// Closest test: `an_answer_writes_ten_times_the_items_of_a_list_and_a_batch_counts_only_those`, which holds the numbers a server sets; this one
// is the same on every server (issue #1632).
#[test]
fn the_items_shown_in_others_take_at_most_64_mb() {
    assert_eq!(check_shown_bytes("author", 64_000_000), Ok(()));
    let refused = check_shown_bytes("author", 64_000_001);
    assert!(
        matches!(&refused, Err(ApiError::TooManyItems(m)) if m.contains("\"author\"") && m.contains(" 64 MB") && m.contains("/export/{collection}")),
        "{refused:?}"
    );
}

// Closest test: `the_items_shown_in_others_take_at_most_64_mb`, whose refusal names a field: this one names none, and is about the items of
// the list itself (issue #1687).
#[test]
fn the_items_of_a_list_take_at_most_64_mb() {
    assert_eq!(check_item_bytes(64_000_000), Ok(()));
    let refused = check_item_bytes(64_000_001);
    let Err(ApiError::TooManyItems(why)) = &refused else {
        panic!("{refused:?}");
    };
    for word in [
        " 64 MB",
        "\"limit\"",
        "\"after\"",
        "\"fields\"",
        "/export/{collection}",
    ] {
        assert!(why.contains(word), "{word}: {why}");
    }
}
