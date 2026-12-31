//! Starting the services over the fakes: the first time, and again over what they hold, as after a change of the operator's settings.

use super::{repositories, Fakes, AT};
use crate::auth::breach::{NoSource, RangeSource};
use crate::Services;
use headla_cache::Cache;
use headla_core::net::hosts::OutboundHosts;
use std::sync::Arc;

/// Services over `fakes` that call `hosts` only; Redis points at a closed port.
pub(super) fn started(
    fakes: &Fakes,
    breach: Arc<dyn RangeSource>,
    hosts: OutboundHosts,
) -> Services {
    let cache = Arc::new(Cache::new("redis://127.0.0.1:1", "headla:test:"));
    let secret = b"0123456789abcdef0123456789abcdef".to_vec();
    let public = "http://127.0.0.1:8800".to_string();
    Services::new_at(
        repositories(fakes),
        cache,
        (secret.into(), fakes.outbox.clone(), public),
        (breach, hosts),
        Arc::new(|| AT),
    )
}

/// The services of `fakes` started again with `list` as the hosts that Headla may call (the settings and the providers start empty).
pub fn calling(fakes: &Fakes, list: &str) -> Services {
    let hosts = OutboundHosts::parse(list).unwrap_or_else(|why| panic!("{why}"));
    started(fakes, Arc::new(NoSource), hosts)
}
