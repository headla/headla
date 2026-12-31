//! Tests of the place in a list that the address keeps: what is written is read back, and an address that is made up opens the first page.

use super::*;

fn filter(field: &str, op: &str, value: &str) -> Filter {
    Filter {
        field: field.into(),
        op: op.into(),
        value: value.into(),
        or: 0,
    }
}

#[test]
fn the_list_as_it_opens_has_no_query() {
    assert_eq!(write(&Place::default()), "");
    assert_eq!(read(""), Place::default());
    assert_eq!(read("?"), Place::default());
}

#[test]
fn a_place_is_written_and_read_back() {
    let place = Place {
        page: 3,
        size: Some(50),
        search: "release notes & more".into(),
        sort: Some(("author".into(), true)),
        filters: vec![
            filter("status", "_eq", "draft"),
            filter("title", "_contains_any_case", "a~b=c&d%"),
        ],
    };
    let query = write(&place);
    assert_eq!(read(&query), place, "{query}");
    assert!(
        query.starts_with(
            "?page=3&size=50&search=release%20notes%20%26%20more&sort=-author&filter="
        ),
        "{query}"
    );
    assert!(!query.contains(' ') && !query.contains("&d%&"), "{query}");
}

#[test]
fn only_what_differs_from_the_first_page_is_written() {
    let only_page = Place {
        page: 2,
        ..Place::default()
    };
    assert_eq!(write(&only_page), "?page=2");
    let only_search = Place {
        search: "x".into(),
        ..Place::default()
    };
    assert_eq!(write(&only_search), "?search=x");
    assert_eq!(
        write(&Place {
            page: 1,
            ..Place::default()
        }),
        ""
    );
}

#[test]
fn an_address_that_is_made_up_is_read_as_far_as_it_makes_sense() {
    assert_eq!(read("?page=0").page, 1);
    assert_eq!(read("?page=-4").page, 1);
    assert_eq!(read("?page=abc").page, 1);
    assert_eq!(read("?size=0").size, None);
    assert_eq!(read("?size=5000").size, None);
    assert_eq!(read("?size=25").size, Some(25));
    assert_eq!(read("?sort=").sort, None);
    assert_eq!(read("?sort=-").sort, None);
    assert_eq!(read("?sort=title").sort, Some(("title".into(), false)));
    assert_eq!(read("?nonsense=1&&=2&page=2").page, 2);
    assert!(read("?filter=nofield").filters.is_empty());
    assert!(read("?filter=~_eq~x").filters.is_empty());
    assert_eq!(read("?filter=a~_eq").filters, vec![filter("a", "_eq", "")]);
}

// The closest test is `a_place_is_written_and_read_back`; it cannot be extended because its place is the one that the list had before the
// filter builder, and this is about the alternatives (OR groups) and several values that the builder added (issue #40).
#[test]
fn alternatives_and_several_values_are_written_and_read_back() {
    let place = Place {
        filters: vec![
            Filter {
                or: 1,
                ..filter("status", "_eq", "draft")
            },
            Filter {
                or: 1,
                ..filter("status", "_eq", "archived")
            },
            Filter::of("views", "_between", &["1".into(), "9".into()], 0),
            filter("title", "_contains_any_case", "a"),
        ],
        ..Place::default()
    };
    let query = write(&place);
    assert!(
        query.contains("filter=1.status~_eq~draft")
            || query.contains("filter=1.status%7E")
            || query.contains("1.status"),
        "{query}"
    );
    assert_eq!(read(&query), place, "{query}");
    // A field that is only a number before a dot is not a group.
    assert_eq!(read("?filter=x.y~_eq~1").filters[0].field, "x.y");
}

#[test]
fn the_address_cannot_carry_more_filters_than_a_list_shows() {
    let many: String = (0..40).map(|i| format!("&filter=f{i}~_eq~x")).collect();
    assert_eq!(read(&many).filters.len(), 20);
}

#[test]
fn percent_encoding_round_trips_any_text() {
    for text in [
        "",
        "plain",
        "a b",
        "é ü ñ 日本",
        "100%",
        "a+b",
        "=&?#/",
        "%zz",
        "%4",
    ] {
        assert_eq!(decode(&encode(text)), text, "{text}");
    }
    assert_eq!(decode("a+b%20c"), "a b c");
    assert_eq!(decode("%41%e6%97%a5"), "A日");
}
