//! Tests of the end of a day in a zone. New file: the closest tests, in `zone_tests.rs`, read an instant in a zone; none goes from a day
//! to an instant. The days of Berlin are in the admin, beside the form that sends them (`features/auth/pages/tokens/expiry.rs`).

use super::*;
use crate::time::{epoch, iso_of, stamp_of};

/// The end of `day` for a clock that is `before` minutes east of UTC until the instant `change`, and `after` from then on.
fn end(day: (i32, u32, u32), before: i64, change: &str, after: i64) -> String {
    let (y, m, d) = day;
    let change = epoch(change).unwrap();
    let clock = |secs: i64| stamp_of(secs + 60 * if secs < change { before } else { after });
    iso_of(day_end(Date::new(y, m, d).unwrap(), clock)).replace("+00:00", "Z")
}

#[test]
fn a_day_ends_at_its_last_second_where_the_clock_is_read() {
    let never = "1970-01-01T00:00:00Z";
    let fixed = |east| end((2026, 12, 31), east, never, east);
    assert_eq!(fixed(0), "2026-12-31T23:59:59Z");
    assert_eq!(fixed(6 * 60 + 30), "2026-12-31T17:29:59Z", "Yangon");
    assert_eq!(fixed(-5 * 60), "2027-01-01T04:59:59Z", "New York");
    assert_eq!(fixed(14 * 60), "2026-12-31T09:59:59Z", "Kiritimati");
    assert_eq!(fixed(-12 * 60), "2027-01-01T11:59:59Z", "the last place");
    // 23 March 2024 in Asunción lasts 25 hours: at 24:00 the clock goes back to 23:00, and the day ends after 23:59:59 came twice.
    let twice = end((2024, 3, 23), -3 * 60, "2024-03-24T03:00:00Z", -4 * 60);
    assert_eq!(twice, "2024-03-24T03:59:59Z");
    // In Nuuk the clock goes from 23:00 to 00:00: the day ends an hour early.
    let short = end((2026, 3, 28), -2 * 60, "2026-03-29T01:00:00Z", -60);
    assert_eq!(short, "2026-03-29T00:59:59Z");
}
