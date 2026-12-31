//! Tests of the items query parser: bracket filters, aggregates, counts, refused values and paging.

use super::*;
use crate::time::DateOrder;

#[test]
fn bracket_filters_become_a_tree_and_join_json_filters() {
    let q = Query::parse(&pairs(&[
        ("filter[author][name][_eq]", "Mara"),
        ("filter", r#"{"status":{"_eq":"published"}}"#),
        ("sort", "-views,title"),
        ("limit", "5"),
        ("page", "3"),
    ]))
    .unwrap_or_default();
    assert_eq!(
        q.filter,
        Some(
            json!({"_and": [{"status": {"_eq": "published"}}, {"author": {"name": {"_eq": "Mara"}}}]})
        )
    );
    assert_eq!(q.sort, vec!["-views", "title"]);
    assert_eq!(q.effective_offset().ok(), Some(10));
    // A name that only begins like the filter is another parameter.
    let other = Query::parse(&pairs(&[("filters", "x"), ("filtered[a]", "x")]));
    assert_eq!(other.map(|q| q.filter), Ok(None));
}

/// Issue #1581: a filter in brackets nests as deep as the JSON form may and no deeper. The closest test,
/// `bad_parameters_are_refused`, only sees refusals; here the JSON form says which depth is still read.
#[test]
fn a_filter_in_brackets_nests_as_deep_as_the_json_form_and_no_deeper() {
    let brackets = |n: usize| format!("filter{}", "[a]".repeat(n));
    let as_json = |n: usize| format!("{}\"x\"{}", r#"{"a":"#.repeat(n), "}".repeat(n));
    let read = |name: &str, value: &str| Query::parse(&pairs(&[(name, value)])).map(|q| q.filter);
    let deepest = read(&brackets(127), "x");
    assert!(matches!(deepest, Ok(Some(_))), "{deepest:?}");
    assert_eq!(deepest, read("filter", &as_json(127)));
    assert!(read("filter", &as_json(128)).is_err());
    let said = "\"filter\" may have at most 127 parts in brackets.";
    let refused = Err(ApiError::InvalidQuery(said.into()));
    // The last one ended the process: the tree was built by one call for each part.
    for deep in [brackets(128), format!("filter{}", "[".repeat(60_000))] {
        assert_eq!(read(&deep, "x"), refused, "{} bytes", deep.len());
    }
    let other = read(&format!("aggregate{}", "[sum]".repeat(128)), "views");
    let said = "\"aggregate\" may have at most 127 parts in brackets.";
    assert_eq!(other, Err(ApiError::InvalidQuery(said.into())));
}

#[test]
fn aggregates_and_fields() {
    let q = Query::parse(&pairs(&[
        ("aggregate[count]", "*"),
        ("aggregate", r#"{"sum": ["views"]}"#),
        ("fields", "title, author.name"),
        ("count", "*"),
    ]))
    .unwrap_or_default();
    assert_eq!(q.aggregate.len(), 2);
    assert_eq!(q.fields, vec!["title", "author.name"]);
    assert!(q.wants_count("matching") && q.wants_count("all"));
}

#[test]
fn counts_are_asked_for_with_count_and_nothing_else_is_a_count() {
    let q = Query::parse(&pairs(&[("count", "matching")])).unwrap_or_default();
    assert!(q.wants_count("matching") && !q.wants_count("all"));
    let both = Query::parse(&pairs(&[("count", "all, matching")])).unwrap_or_default();
    assert!(both.wants_count("matching") && both.wants_count("all"));
    assert!(!Query::default().wants_count("all"));
    // Issue #525: the estimate is asked for by name; `*` stays the two exact counts.
    let estimate = Query::parse(&pairs(&[("count", "estimate,all")])).unwrap_or_default();
    assert!(estimate.wants_count("estimate") && estimate.wants_count("all"));
    let star = Query::parse(&pairs(&[("count", "*")])).unwrap_or_default();
    assert!(!star.wants_count("estimate") && star.wants_count("matching"));
    let refused = Query::parse(&pairs(&[("count", "guess")])).err();
    assert!(
        matches!(&refused, Some(ApiError::InvalidQuery(m))
            if **m == *"\"count\" is a list of \"all\", \"matching\", \"estimate\"."),
        "{refused:?}"
    );
    for bad in ["total", "all,some", "ALL", "1"] {
        assert!(Query::parse(&pairs(&[("count", bad)])).is_err(), "{bad}");
    }
    // A parameter that is no longer one is not a count.
    let other = Query::parse(&pairs(&[("meta", "*")])).unwrap_or_default();
    assert!(!other.wants_count("all") && !other.wants_count("matching"));
}

#[test]
fn bad_parameters_are_refused() {
    assert!(Query::parse(&pairs(&[("limit", "-2")])).is_err());
    assert!(Query::parse(&pairs(&[("limit", "ten")])).is_err());
    // Issue #1490: an answer holds at most 10,000 items; the refusal names the number and where the rest is read.
    assert!(Query::parse(&pairs(&[("limit", "10000")])).is_ok());
    let Err(ApiError::InvalidQuery(why)) = Query::parse(&pairs(&[("limit", "10001")])) else {
        panic!("a limit above the largest is refused");
    };
    for word in ["\"limit\"", "10000", "\"after\"", "/export/"] {
        assert!(why.contains(word), "{word}: {why}");
    }
    assert!(Query::parse(&pairs(&[("filter", "[1]")])).is_err());
    assert!(Query::parse(&pairs(&[("filter", "{")])).is_err());
    assert!(Query::parse(&pairs(&[("aggregate[median]", "views")])).is_err());
    assert!(Query::parse(&pairs(&[("page", "-1")])).is_err());
    // Issue #525: `after` is a cursor of an earlier answer or `start`, and it does not mix with the other ways to page.
    let cursor = Cursor::encode(&[json!(5), json!(9)]);
    for bad in [
        vec![("after", "zz")],
        vec![("after", "7b7d")],
        // `[]`: a cursor holds at least the `id` of a row.
        vec![("after", "5b5d")],
        vec![("after", "")],
        vec![("after", "start"), ("page", "2")],
        vec![("after", "start"), ("offset", "20")],
        vec![("after", cursor.as_str()), ("aggregate[count]", "*")],
    ] {
        let refused = Query::parse(&pairs(&bad));
        assert!(matches!(refused, Err(ApiError::InvalidQuery(_))), "{bad:?}");
    }
    for locale in ["en_US", "EN", "english", "en-<b>", "x"] {
        assert!(
            Query::parse(&pairs(&[("locale", locale)])).is_err(),
            "{locale}"
        );
    }
}

/// Issue #525: keyset paging. New test because the closest one, `bad_parameters_are_refused`, only checks refusals (it
/// takes the refused `after` values); this one reads the cursor back from the text an answer gives.
#[test]
fn after_is_the_start_or_a_cursor_that_reads_back_the_values_it_was_made_of() {
    let start = Query::parse(&pairs(&[("after", "start")])).unwrap_or_default();
    assert_eq!(start.after, Some(Cursor::Start));
    let values = vec![json!(99_812), json!("Mara"), Value::Null, json!(41)];
    let text = Cursor::encode(&values);
    assert!(
        text.chars().all(|c| c.is_ascii_hexdigit()),
        "{text}: safe in a URL as it is"
    );
    let q =
        Query::parse(&pairs(&[("after", text.as_str()), ("sort", "-views")])).unwrap_or_default();
    assert_eq!(q.after, Some(Cursor::From(values)));
    assert_eq!(Query::default().after, None);
    let long = Cursor::encode(&[json!("x".repeat(5_000))]);
    assert!(
        Query::parse(&pairs(&[("after", long.as_str())])).is_err(),
        "a cursor is short; a long one is refused before it is read"
    );
    // `["x…"]` is the text and 4 more bytes, two digits each: 2,044 letters make the longest cursor read, one more is refused.
    let of = |n: usize| Cursor::encode(&[json!("x".repeat(n))]);
    assert_eq!(of(2_044).len(), crate::items::MAX_CURSOR);
    assert!(
        Cursor::parse(&of(2_044)).is_ok(),
        "a cursor of the longest length is read"
    );
    assert!(Cursor::parse(&of(2_045)).is_err());
    // Issue #1010: every cursor made of a row is read back, whatever its text: at the limit the values, past it the key alone.
    // `["x…",7]` is the text and 6 more bytes; `\u{e9}` is two bytes, a line break is written as two.
    let after = |text: String, id: Value| {
        let made = Cursor::encode(&[json!(text), id]);
        assert!(made.len() <= crate::items::MAX_CURSOR);
        Cursor::parse(&made)
    };
    let row = |id: i64| Ok(Cursor::Row(crate::Key::Number(id)));
    let fits = "x".repeat(2_042);
    let whole = Cursor::From(vec![json!(fits), json!(7)]);
    assert_eq!(after(fits, json!(7)), Ok(whole.clone()));
    assert_eq!(after("x".repeat(2_043), json!(7)), row(7));
    assert_eq!(after("\u{e9}".repeat(1_022), json!(8)), row(8));
    assert_eq!(after("\n".repeat(1_022), json!(9)), row(9));
    let home = after("x".repeat(9_000), json!("home"));
    assert_eq!(
        home.as_ref().ok(),
        crate::Key::read("home").map(Cursor::Row).as_ref()
    );
    // The text and the JSON of a cursor are what `after` reads.
    for c in [Cursor::Start, whole, home.unwrap_or(Cursor::Start)] {
        assert_eq!(Cursor::parse(&c.to_string()), Ok(c.clone()));
        assert_eq!(json!(c), json!(c.to_string()));
    }
    // `{"ix":7}`, `{"id":7,"a":1}` and `{"id":1.5}` name no row.
    for bad in [
        "7b226978223a377d",
        "7b226964223a372c2261223a317d",
        "7b226964223a312e357d",
    ] {
        assert!(Cursor::parse(bad).is_err(), "{bad}");
    }
}

// Closest test: bad_parameters_are_refused, which only sees refusals; this one reads what a good `locale` means (issue #292).
#[test]
fn a_locale_gives_the_order_a_typed_day_of_the_search_is_read_in() {
    let order = |list: &[(&str, &str)]| Query::parse(&pairs(list)).map(|q| q.date_order()).ok();
    assert_eq!(order(&[("locale", "en-US")]), Some(DateOrder::Mdy));
    assert_eq!(order(&[("locale", "en-GB")]), Some(DateOrder::Dmy));
    assert_eq!(order(&[("locale", "ja")]), Some(DateOrder::Ymd));
    // No locale (or an empty one): the order is not known, and only the days that cannot be mixed up are read.
    assert_eq!(order(&[]), Some(DateOrder::Ymd));
    assert_eq!(order(&[("locale", "")]), Some(DateOrder::Ymd));
    let q = Query::parse(&pairs(&[("locale", " pt-BR ")])).unwrap_or_default();
    assert_eq!(q.locale.as_deref(), Some("pt-BR"));
}

/// Issue #770: paging is checked arithmetic. A page whose offset does not fit is an error, never a panic or a
/// wrapped offset; the parser refuses it, so every route answers 400 before it reads anything. The offset has to
/// fit the database's signed 64-bit OFFSET, so `offset` above `i64::MAX` is refused too.
#[test]
fn an_offset_that_does_not_fit_is_refused() {
    let huge = Query {
        page: Some(i64::MAX as usize),
        limit: 1000,
        ..Query::default()
    };
    assert!(huge.effective_offset().is_err());
    let max = i64::MAX.to_string();
    for bad in [
        vec![("page", max.as_str()), ("limit", "1000")],
        vec![("offset", "9223372036854775808")],
        vec![("page", "18446744073709551615"), ("limit", "2")],
    ] {
        let refused = Query::parse(&pairs(&bad));
        assert!(matches!(refused, Err(ApiError::InvalidQuery(_))), "{bad:?}");
    }
    let last = Query::parse(&pairs(&[("offset", max.as_str())])).map(|q| q.effective_offset());
    assert_eq!(last.ok().and_then(Result::ok), Some(i64::MAX));
}

/// Pages count from 1, but `page=0` was read as page 1 in release 0.1.0 and still is: a client of that release keeps
/// working (issues #562 and #756; the OpenAPI document says pages count from 1 and 0 is read as 1).
#[test]
fn page_zero_is_still_the_first_page() {
    let zero = Query::parse(&pairs(&[("page", "0"), ("limit", "10")])).unwrap_or_default();
    let one = Query::parse(&pairs(&[("page", "1"), ("limit", "10")])).unwrap_or_default();
    let two = Query::parse(&pairs(&[("page", "2"), ("limit", "10")])).unwrap_or_default();
    assert_eq!(zero.page, Some(0));
    assert_eq!(
        (
            zero.effective_offset().ok(),
            one.effective_offset().ok(),
            two.effective_offset().ok()
        ),
        (Some(0), Some(0), Some(10))
    );
    // Issue #808: the refusal says what is allowed, including 0.
    let refused = Query::parse(&pairs(&[("page", "-1")])).err();
    assert!(
        matches!(&refused, Some(ApiError::InvalidQuery(m))
            if **m == *"\"page\" has to be a whole number, 0 or more; 0 is read as 1."),
        "{refused:?}"
    );
}

/// The page counts only with a positive limit: with `limit = 0` or `limit = -1` (no limit) the page is ignored and
/// `offset` is the answer, never an error; with a positive limit the page still multiplies. New test because the
/// closest one, `page_zero_is_still_the_first_page`, is about page 0 read as page 1 and always uses a positive limit.
#[test]
fn the_page_is_ignored_unless_the_limit_is_positive() {
    let at = |limit: i64| Query {
        page: Some(3),
        limit,
        offset: 7,
        ..Query::default()
    };
    assert_eq!(at(0).effective_offset().ok(), Some(7));
    assert_eq!(at(-1).effective_offset().ok(), Some(7));
    assert_eq!(at(10).effective_offset().ok(), Some(20));
}
