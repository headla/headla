//! The rate-limit policies. For sign-in: how many failures are free and how long each
//! further failure locks the address or the email for. For the API in general: how many
//! requests a caller may make a minute. Pure arithmetic; counting is the services' job (Redis,
//! or memory when Redis is down). Every counter of a client address is named by [`address_key`].

use std::net::{IpAddr, Ipv6Addr};

/// How a kind of key (an address, an email) backs off after failed sign-ins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    /// Failures allowed before the first lock.
    pub free: u32,
    /// The first lock, in seconds; every further failure doubles it.
    pub base_secs: u64,
    /// The longest lock, in seconds. Nobody is ever locked out for good.
    pub max_secs: u64,
}

/// The failures of one email before its first lock.
const EMAIL_FREE: u32 = 5;
/// The failures of one client address before its first lock.
const ADDRESS_FREE: u32 = 20;
/// The first lock of both.
const FIRST_LOCK_SECS: u64 = 60;
/// The longest lock of both.
const LONGEST_LOCK_SECS: u64 = 900;

/// An email: five wrong tries, then 1, 2, 4, 8 and at most 15 minutes.
pub const PER_EMAIL: Backoff = Backoff {
    free: EMAIL_FREE,
    base_secs: FIRST_LOCK_SECS,
    max_secs: LONGEST_LOCK_SECS,
};

/// A client address: more room, because many people can share one address.
pub const PER_IP: Backoff = Backoff {
    free: ADDRESS_FREE,
    base_secs: FIRST_LOCK_SECS,
    max_secs: LONGEST_LOCK_SECS,
};

/// The reads (`GET`, `HEAD`) one caller may make in a minute, unless the server sets another number.
const READS_PER_MINUTE: u32 = 600;
/// The writes (every other method) one caller may make in a minute, unless the server sets another number.
const WRITES_PER_MINUTE: u32 = 120;

/// How many requests one caller (a person, an API token, or an address that has no valid
/// credential) may make in a minute. Writes have their own, lower, limit. 0 means no limit. And how many items one
/// answer to such a request holds, which the number of requests alone does not bound (issue #1490).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiLimits {
    pub reads_per_minute: u32,
    pub writes_per_minute: u32,
    pub max_limit: crate::items::MaxLimit,
}

impl Default for ApiLimits {
    /// Generous for people and scripts that work normally, far below what bulk reading or
    /// writing at full speed needs: 600 reads and 120 writes a minute.
    fn default() -> ApiLimits {
        ApiLimits {
            reads_per_minute: READS_PER_MINUTE,
            writes_per_minute: WRITES_PER_MINUTE,
            max_limit: Default::default(),
        }
    }
}

impl ApiLimits {
    /// The limit for a read (`GET`, `HEAD`) or a write (every other method).
    pub fn per_minute(&self, write: bool) -> u32 {
        if write {
            self.writes_per_minute
        } else {
            self.reads_per_minute
        }
    }

    /// The limit of the counter `key`: half of it, at least one, for [`UNKNOWN_ADDRESS_KEY`]; 0 stays no limit.
    pub fn per_minute_of(&self, key: &str, write: bool) -> u32 {
        let limit = self.per_minute(write);
        if key == UNKNOWN_ADDRESS_KEY {
            limit.div_ceil(2)
        } else {
            limit
        }
    }
}

/// The counter of every request whose client address is not known (no peer address): they share it, with half the
/// limit ([`ApiLimits::per_minute_of`]), so such requests are never unlimited and one such client cannot use a whole
/// limit (issue #627).
pub const UNKNOWN_ADDRESS_KEY: &str = "ip:unknown";

/// The counter of a client address, for the general limit and every address counter of the sign-in limiter;
/// [`UNKNOWN_ADDRESS_KEY`] when it is not known. An IPv4 address counts whole. An IPv6 address counts by its /64 prefix,
/// because one home or cloud connection holds a whole /64 and could take a new address for every few guesses (issue #750);
/// an IPv4-mapped IPv6 address counts as its IPv4 address. Text that is no address counts as it is.
pub fn address_key(ip: Option<&str>) -> String {
    let Some(ip) = ip else {
        return UNKNOWN_ADDRESS_KEY.to_string();
    };
    match ip.parse::<IpAddr>().map(|a| a.to_canonical()) {
        Ok(IpAddr::V6(v6)) => {
            let mut s = v6.segments();
            s[4..].fill(0);
            format!("ip:{}/64", Ipv6Addr::from(s))
        }
        Ok(IpAddr::V4(v4)) => format!("ip:{v4}"),
        Err(_) => format!("ip:{ip}"),
    }
}

/// Failures are forgotten after this long without a new one (one hour).
pub const FAILURE_MEMORY_SECS: u64 = 3600;

impl Backoff {
    /// Seconds a key stays locked after its `failures`-th failure (0 = not locked).
    pub fn lock_secs(&self, failures: u32) -> u64 {
        if failures <= self.free {
            return 0;
        }
        let doublings = (failures - self.free - 1).min(32);
        self.base_secs
            .saturating_mul(1u64 << doublings)
            .min(self.max_secs)
    }
}

/// An email as it is counted: trimmed and lowercase, so `Ann@x.com` and
/// `ann@x.com ` share one counter.
pub fn email_key(email: &str) -> String {
    email.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_free_failures_do_not_lock() {
        for n in 0..=PER_EMAIL.free {
            assert_eq!(PER_EMAIL.lock_secs(n), 0, "failure {n}");
        }
        assert_eq!(PER_IP.lock_secs(PER_IP.free), 0);
    }

    #[test]
    fn each_further_failure_doubles_the_lock_up_to_the_maximum() {
        let locks: Vec<u64> = (5..=12).map(|n| PER_EMAIL.lock_secs(n)).collect();
        assert_eq!(locks, vec![0, 60, 120, 240, 480, 900, 900, 900]);
    }

    #[test]
    fn the_lock_never_shrinks_and_never_overflows() {
        let mut last = 0;
        for n in 0..200 {
            let now = PER_IP.lock_secs(n);
            assert!(now >= last && now <= PER_IP.max_secs);
            last = now;
        }
        assert_eq!(PER_IP.lock_secs(u32::MAX), PER_IP.max_secs);
    }

    #[test]
    fn writes_have_a_lower_limit_than_reads() {
        let l = ApiLimits::default();
        assert_eq!((l.per_minute(false), l.per_minute(true)), (600, 120));
    }

    /// Issue #750. Closest test: `requests_without_a_known_address_share_one_key_with_half_the_limit`, which is about the
    /// shared unknown key and its half limit; the IPv6 grouping is its own rule, so it gets its own test.
    #[test]
    fn ipv6_addresses_count_per_64_prefix_and_ipv4_stays_whole() {
        let a = address_key(Some("2001:db8:1:2:aaaa::1"));
        assert_eq!(a, "ip:2001:db8:1:2::/64");
        assert_eq!(address_key(Some("2001:db8:1:2:ffff:ffff:ffff:ffff")), a);
        assert_eq!(address_key(Some("2001:db8:1:3::1")), "ip:2001:db8:1:3::/64");
        assert_eq!(address_key(Some("::ffff:1.2.3.4")), "ip:1.2.3.4");
        assert_eq!(address_key(Some("1.2.3.4")), "ip:1.2.3.4");
        assert_eq!(address_key(Some("1.2.3.5")), "ip:1.2.3.5");
        assert_eq!(
            address_key(Some("unknown")),
            UNKNOWN_ADDRESS_KEY,
            "text that is no address stays as it is"
        );
    }

    #[test]
    fn requests_without_a_known_address_share_one_key_with_half_the_limit() {
        assert_eq!(address_key(Some("203.0.113.9")), "ip:203.0.113.9");
        assert_eq!(address_key(None), UNKNOWN_ADDRESS_KEY);
        let l = ApiLimits::default();
        assert_eq!(l.per_minute_of("ip:203.0.113.9", false), 600);
        assert_eq!(l.per_minute_of("user:ann", true), 120);
        assert_eq!(l.per_minute_of(UNKNOWN_ADDRESS_KEY, false), 300);
        assert_eq!(l.per_minute_of(UNKNOWN_ADDRESS_KEY, true), 60);
        let small = ApiLimits {
            reads_per_minute: 1,
            writes_per_minute: 0,
            ..ApiLimits::default()
        };
        assert_eq!(
            small.per_minute_of(UNKNOWN_ADDRESS_KEY, false),
            1,
            "never 0"
        );
        assert_eq!(
            small.per_minute_of(UNKNOWN_ADDRESS_KEY, true),
            0,
            "off stays off"
        );
        let odd = ApiLimits {
            reads_per_minute: 5,
            writes_per_minute: 3,
            ..ApiLimits::default()
        };
        assert_eq!(
            (
                odd.per_minute_of(UNKNOWN_ADDRESS_KEY, false),
                odd.per_minute_of(UNKNOWN_ADDRESS_KEY, true)
            ),
            (3, 2)
        );
    }

    #[test]
    fn emails_are_counted_without_case_or_spaces() {
        assert_eq!(email_key("  Ann@Example.COM "), "ann@example.com");
    }
}
