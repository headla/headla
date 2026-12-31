//! The end of a calendar day where a person is: a day of a form ("31 December") becomes the one moment it ends at.

use super::civil::Date;
use super::stamp::Stamp;

/// The last second of `day` (seconds since 1970) in the zone whose clock is `clock`: what that clock reads at an instant. The clock is
/// asked, no offset is added, so a day of 23 or 25 hours and a day that ends before its last hour are as long as they are there.
pub fn day_end(day: Date, clock: impl Fn(i64) -> Stamp) -> i64 {
    let over = |secs: i64| {
        let t = clock(secs);
        (t.year as i32, t.month, t.day) > (day.y, day.m, day.d)
    };
    // At 00:00 UTC of the day it is not over anywhere, and three days later (2^18 seconds) it is over everywhere: halves of that find
    // the last second at which it is not.
    let start = day.to_days() * 86_400;
    (0..18).rev().fold(start, |last, bit| {
        let next = last + (1 << bit);
        if over(next) {
            last
        } else {
            next
        }
    })
}

#[cfg(test)]
#[path = "day_end_tests.rs"]
mod tests;
