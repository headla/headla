//! The outage of Redis, said once (OWASP ASVS 5.0.0 V16.3.4: "security control failures such as
//! backend TLS failures" are logged; OWASP Logging Cheat Sheet, "Which events to log": application
//! errors and system events). The cache falls back to PostgreSQL without a word for the caller, so
//! a Redis whose TLS certificate expired, or that is down, would only show as slowness. The first
//! failure of an outage is a `sys_connect_fail` event and the first success after it a
//! `sys_connect_ok` event, with the same target (`headla::security`) as the server's other
//! events: one line per outage, not one per miss. The reason is the error text, written through
//! `headla_core::log::safe`; it never holds the address with its password.

use crate::Cache;
use headla_core::log::safe;
use std::sync::atomic::Ordering;

impl Cache {
    /// Redis could not be used: say so, unless this outage was said already.
    pub(crate) fn lost(&self, reason: &str) {
        if !self.down.swap(true, Ordering::SeqCst) {
            tracing::error!(
                target: "headla::security",
                event = "sys_connect_fail",
                "event=sys_connect_fail component=redis reason={}",
                safe(reason)
            );
        }
    }

    /// Redis answered: say so when an outage was said.
    pub(crate) fn recovered(&self) {
        if self.down.swap(false, Ordering::SeqCst) {
            tracing::info!(
                target: "headla::security",
                event = "sys_connect_ok",
                "event=sys_connect_ok component=redis"
            );
        }
    }
}
