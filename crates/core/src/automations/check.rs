//! The rules for a webhook: its name, its address (HTTPS only; plain `http://` is for this machine alone, so a test receiver on
//! `localhost` works and nothing travels in the clear to another machine), the events and the collections it listens to.

use super::model::{WebhookPatch, WEBHOOK_EVENTS};
use crate::error::{ApiError, ApiResult};
use crate::items::told;
use crate::model::valid_identifier;
use crate::net::outbound::is_unsuitable_ip;
use crate::net::transport::{host_of, is_local_host};
use std::net::IpAddr;

/// The longest name a webhook has.
pub const MAX_WEBHOOK_NAME_LEN: usize = 80;
/// The longest address a webhook has.
pub const MAX_WEBHOOK_URL_LEN: usize = 2048;
/// Most collections one webhook lists.
pub const MAX_WEBHOOK_COLLECTIONS: usize = 100;

/// The name, trimmed.
pub fn check_webhook_name(name: &str) -> ApiResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ApiError::field("name", "A webhook needs a name."));
    }
    if name.chars().count() > MAX_WEBHOOK_NAME_LEN {
        return Err(ApiError::field(
            "name",
            format!("The name can have at most {MAX_WEBHOOK_NAME_LEN} characters."),
        ));
    }
    Ok(name.to_string())
}

fn bad_url(why: &str) -> ApiError {
    ApiError::field("url", why)
}

/// The address, trimmed and checked: `https://` (or `http://` for this machine), a host, no credentials in it.
pub fn check_webhook_url(url: &str) -> ApiResult<String> {
    let url = url.trim();
    if url.is_empty() {
        return Err(bad_url("A webhook needs an address."));
    }
    if url.len() > MAX_WEBHOOK_URL_LEN {
        return Err(bad_url(&format!(
            "The address can have at most {MAX_WEBHOOK_URL_LEN} characters."
        )));
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad_url(
            "The address can't have spaces or control characters.",
        ));
    }
    let lower = url.to_ascii_lowercase();
    let (secure, rest) = if let Some(r) = lower.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = lower.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(bad_url("The address has to start with https://."));
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err(bad_url(
            "The address can't have a user name or password in it.",
        ));
    }
    let host = host_of(url);
    if host.is_empty() {
        return Err(bad_url("The address has no host."));
    }
    if !secure && !is_local_host(&host) {
        return Err(bad_url(
            "The address has to start with https://. Plain http:// is only for this machine (localhost).",
        ));
    }
    if host.parse::<IpAddr>().is_ok_and(is_unsuitable_ip) {
        return Err(bad_url("This address can't be reached from a webhook."));
    }
    Ok(url.to_string())
}

/// The events, each one of [`WEBHOOK_EVENTS`], without repeats and in the order they are shown; at least one.
pub fn check_webhook_events(events: &[String]) -> ApiResult<Vec<String>> {
    if let Some(bad) = events
        .iter()
        .find(|e| !WEBHOOK_EVENTS.contains(&e.as_str()))
    {
        return Err(ApiError::field(
            "events",
            format!(
                "\"{bad}\" is not an event. Use created, updated or deleted.",
                bad = told(bad)
            ),
        ));
    }
    let picked: Vec<String> = WEBHOOK_EVENTS
        .into_iter()
        .filter(|w| events.iter().any(|e| e == w))
        .map(String::from)
        .collect();
    if picked.is_empty() {
        return Err(ApiError::field(
            "events",
            "Pick at least one event: created, updated or deleted.",
        ));
    }
    Ok(picked)
}

/// The collections, each a key of the right shape, without repeats (whether each exists is the service's to check).
pub fn check_webhook_collections(collections: &[String]) -> ApiResult<Vec<String>> {
    if collections.len() > MAX_WEBHOOK_COLLECTIONS {
        return Err(ApiError::field(
            "collections",
            format!("At most {MAX_WEBHOOK_COLLECTIONS} collections."),
        ));
    }
    let mut out: Vec<String> = Vec::new();
    for c in collections {
        let c = c.trim();
        if !valid_identifier(c) {
            return Err(ApiError::field(
                "collections",
                format!("\"{c}\" is not the key of a collection.", c = told(c)),
            ));
        }
        if !out.iter().any(|o| o == c) {
            out.push(c.to_string());
        }
    }
    Ok(out)
}

/// Does a webhook with these `events` and `collections` listen to `event` (an item event name) of `collection`? No collections listed
/// means every collection.
pub fn listens_to(
    events: &[String],
    collections: &[String],
    event: &str,
    collection: &str,
) -> bool {
    super::model::webhook_event(event).is_some_and(|w| events.iter().any(|e| e == w))
        && (collections.is_empty() || collections.iter().any(|c| c == collection))
}

/// The fields a person gave, each checked and in its clean form (a field left out stays out). For a new webhook `new` makes the name, the
/// address and the events required, and fills in the defaults: every collection, switched on.
pub fn check_webhook_patch(patch: &WebhookPatch, new: bool) -> ApiResult<WebhookPatch> {
    let name = match (&patch.name, new) {
        (Some(n), _) => Some(check_webhook_name(n)?),
        (None, true) => Some(check_webhook_name("")?),
        (None, false) => None,
    };
    let url = match (&patch.url, new) {
        (Some(u), _) => Some(check_webhook_url(u)?),
        (None, true) => Some(check_webhook_url("")?),
        (None, false) => None,
    };
    let events = match (&patch.events, new) {
        (Some(e), _) => Some(check_webhook_events(e)?),
        (None, true) => Some(check_webhook_events(&[])?),
        (None, false) => None,
    };
    let collections = match (&patch.collections, new) {
        (Some(c), _) => Some(check_webhook_collections(c)?),
        (None, true) => Some(vec![]),
        (None, false) => None,
    };
    Ok(WebhookPatch {
        name,
        url,
        collections,
        events,
        enabled: patch.enabled.or(new.then_some(true)),
    })
}
