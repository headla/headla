//! Property tests for the items query parser: it never panics, keeps its
//! invariants, and reads numbers and bracket filters exactly.

use headla_core::Query;
use proptest::prelude::*;
use serde_json::json;

fn key() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("fields".to_string()),
        Just("sort".to_string()),
        Just("limit".to_string()),
        Just("offset".to_string()),
        Just("page".to_string()),
        Just("search".to_string()),
        Just("meta".to_string()),
        Just("filter".to_string()),
        Just("aggregate".to_string()),
        "filter(\\[[a-z_]{1,6}\\]){1,3}",
        "aggregate\\[[a-zA-Z]{1,8}\\]",
        ".{0,12}",
    ]
}

proptest! {
    #[test]
    fn never_panics_and_keeps_limits(pairs in prop::collection::vec((key(), ".{0,24}"), 0..8)) {
        if let Ok(q) = Query::parse(&pairs) {
            prop_assert!(q.limit >= -1);
            prop_assert!(!q.fields.is_empty());
            if let Some(f) = &q.filter {
                prop_assert!(f.is_object());
            }
        }
    }

    #[test]
    fn numbers_round_trip(limit in -1i64..=10_000, offset in 0usize..1_000_000) {
        let pairs = vec![("limit".to_string(), limit.to_string()), ("offset".to_string(), format!(" {offset} "))];
        let q = Query::parse(&pairs);
        prop_assert!(q.is_ok());
        let q = q.unwrap_or_default();
        prop_assert_eq!((q.limit, q.offset), (limit, offset));
    }

    #[test]
    fn limits_below_minus_one_are_refused(limit in i64::MIN..-1) {
        prop_assert!(Query::parse(&[("limit".to_string(), limit.to_string())]).is_err());
    }

    /// Issue #1490: no answer holds more than 10,000 items unless the server says so.
    #[test]
    fn limits_above_the_largest_are_refused(limit in 10_001i64..=i64::MAX) {
        prop_assert!(Query::parse(&[("limit".to_string(), limit.to_string())]).is_err());
    }

    #[test]
    fn bracket_filters_build_the_tree(field in "[a-z_]{1,10}", op in "_[a-z]{2,6}", value in ".{0,20}") {
        let q = Query::parse(&[(format!("filter[{field}][{op}]"), value.clone())]);
        prop_assert_eq!(q.ok().and_then(|q| q.filter), Some(json!({ field: { op: value } })));
    }

    #[test]
    fn pages_turn_into_offsets(limit in 1i64..500, page in 1usize..1_000) {
        let pairs = vec![("limit".to_string(), limit.to_string()), ("page".to_string(), page.to_string())];
        let q = Query::parse(&pairs).unwrap_or_default();
        prop_assert_eq!(q.effective_offset().ok(), Some((page as i64 - 1) * limit));
    }

    /// Issue #770: any `page` and `limit` either give the exact offset (worked out in 128 bits) or are refused when that
    /// offset does not fit a signed 64-bit number; never a panic or a wrapped offset. (`limit` up to the largest one, issue #1490.)
    #[test]
    fn huge_pages_are_refused_not_wrapped(limit in 1i64..=10_000, page in 1u64..=u64::MAX) {
        let pairs = vec![("limit".to_string(), limit.to_string()), ("page".to_string(), page.to_string())];
        let exact = u128::from(page - 1) * limit as u128;
        let offset = Query::parse(&pairs).and_then(|q| q.effective_offset());
        if exact <= i64::MAX as u128 {
            prop_assert_eq!(offset.ok().map(|o| o as u128), Some(exact));
        } else {
            prop_assert!(offset.is_err());
        }
    }
}
