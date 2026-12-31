//! Calendar dates and clock times without a time zone: the arithmetic the date inputs, the calendar, the
//! server's clock and the exports need (days in a month, the weekday, moving by days, months and years)
//! and ISO 8601 reading and writing (`2026-11-26`, `09:30`). Pure code, unit-tested: this is the one
//! place that computes a civil date; the browser is only asked for today's date (`platform::time`).

/// A day of the Gregorian calendar.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

/// Days in month `m` (1 to 12) of year `y`.
pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    /// The date, when it exists (`2026-02-30` does not).
    pub fn new(y: i32, m: u32, d: u32) -> Option<Date> {
        let ok = (1..=9999).contains(&y) && (1..=12).contains(&m) && d >= 1;
        (ok && d <= days_in_month(y, m)).then_some(Date { y, m, d })
    }

    /// Days since 1970-01-01 (negative before it).
    pub fn to_days(self) -> i64 {
        let y = i64::from(self.y) - i64::from(self.m <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.m);
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.d) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The date `n` days after 1970-01-01.
    pub fn from_days(n: i64) -> Date {
        let z = n + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400) as i32 + i32::from(m <= 2);
        Date { y, m, d }
    }

    /// 0 for Sunday to 6 for Saturday.
    pub fn weekday(self) -> u32 {
        (self.to_days() + 4).rem_euclid(7) as u32
    }

    pub fn add_days(self, n: i64) -> Date {
        Date::from_days(self.to_days() + n)
    }

    /// `n` months later (earlier when negative); a day that does not exist there becomes the last
    /// day of the month (31 January plus one month is 28 or 29 February).
    pub fn add_months(self, n: i32) -> Date {
        let total = self.y * 12 + self.m as i32 - 1 + n;
        let (y, m) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
        let y = y.clamp(1, 9999);
        Date {
            y,
            m,
            d: self.d.min(days_in_month(y, m)),
        }
    }

    pub fn add_years(self, n: i32) -> Date {
        self.add_months(n * 12)
    }

    /// `2026-11-26`.
    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }

    /// Read `2026-11-26` exactly (the form of the API).
    pub fn parse_iso(s: &str) -> Option<Date> {
        let mut p = s.trim().split('-');
        let (y, m, d) = (p.next()?, p.next()?, p.next()?);
        if p.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
            return None;
        }
        Date::new(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
    }
}

/// A clock time of one day.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Time {
    pub h: u32,
    pub mi: u32,
}

impl Time {
    pub fn new(h: u32, mi: u32) -> Option<Time> {
        (h < 24 && mi < 60).then_some(Time { h, mi })
    }

    /// `09:30`.
    pub fn iso(self) -> String {
        format!("{:02}:{:02}", self.h, self.mi)
    }

    /// Read `9:30`, `09:30`, `0930` or `09:30:15` (the seconds are dropped).
    pub fn parse(s: &str) -> Option<Time> {
        let s = s.trim();
        let (h, rest) = match s.split_once(':') {
            Some((h, rest)) => (h, rest),
            None if s.len() == 4 => s.split_at(2),
            None => return None,
        };
        let mi = rest.split(':').next()?;
        let digits = |t: &str, n: std::ops::RangeInclusive<usize>| {
            n.contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit())
        };
        if !digits(h, 1..=2) || !digits(mi, 2..=2) {
            return None;
        }
        Time::new(h.parse().ok()?, mi.parse().ok()?)
    }

    /// `n` minutes later, around midnight.
    pub fn add_minutes(self, n: i32) -> Time {
        let total = (self.h as i32 * 60 + self.mi as i32 + n).rem_euclid(1440);
        Time {
            h: (total / 60) as u32,
            mi: (total % 60) as u32,
        }
    }
}

#[cfg(test)]
#[path = "civil_tests.rs"]
mod tests;
