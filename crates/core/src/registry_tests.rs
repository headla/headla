//! Tests of the registry: lookup, order, extension and duplicate ids.

use super::{Entry, Registry};

struct Thing(&'static str, u16);

impl Entry for Thing {
    fn id(&self) -> &'static str {
        self.0
    }
    fn order(&self) -> u16 {
        self.1
    }
}

static A: Thing = Thing("a", 20);
static B: Thing = Thing("b", 10);
static C: Thing = Thing("c", 10);
static EXTRA: Thing = Thing("extra", 5);

#[test]
fn entries_are_found_by_id_and_listed_by_order_then_id() {
    let r = Registry::new(vec![&A, &C, &B]);
    assert_eq!(r.ids().collect::<Vec<_>>(), ["b", "c", "a"]);
    assert_eq!(r.get("a").map(|e| e.id()), Some("a"));
    assert!(r.get("zzz").is_none());
    assert_eq!(r.all().len(), 3);
    assert_eq!(format!("{r:?}"), "[\"b\", \"c\", \"a\"]");
}

#[test]
fn an_extension_adds_an_entry_in_its_place() {
    let r = Registry::new(vec![&A, &B]).with(&EXTRA);
    assert_eq!(r.ids().collect::<Vec<_>>(), ["extra", "b", "a"]);
}

#[test]
fn a_duplicate_id_is_reported() {
    assert!(Registry::new(vec![&A, &B]).duplicate_ids().is_empty());
    assert_eq!(Registry::new(vec![&A, &B, &A]).duplicate_ids(), ["a"]);
    // Two halves of one family (the core's and the SQL's) agree when each id is in both, once (issue #976).
    let half = Registry::new(vec![&A, &B]);
    assert!(half.ids_apart_from(&Registry::new(vec![&B, &A])).is_empty());
    assert_eq!(
        half.ids_apart_from(&Registry::new(vec![&A, &EXTRA])),
        ["b", "extra"]
    );
    assert_eq!(Registry::new(vec![&A, &B, &A]).ids_apart_from(&half), ["a"]);
}
