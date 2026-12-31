//! An activity-log entry a service asks the repository to write in the same
//! transaction as the change it describes.

use crate::access::Caller;
use crate::activity::sent::{kept_agent, kept_request_id};
use crate::jobs::{Attachments, NewLink, PendingJob};
use serde_json::Value;

/// Every action the activity log records: the one list the admin shows readable labels for (a test
/// there fails when one has none) and the self-test writes an entry of each from.
pub const ACTIONS: [&str; 30] = [
    "create",
    "update",
    "rename",
    "delete",
    "login",
    "login_failed",
    "logout",
    "invite",
    "invite_accepted",
    "password_changed",
    "password_reset_requested",
    "password_reset",
    "email_change_requested",
    "email_changed",
    "two_factor_enabled",
    "two_factor_disabled",
    "two_factor_codes_renewed",
    "two_factor_reset",
    "secret_rotated",
    "session_ended",
    "sessions_ended",
    "revoke",
    "cancel",
    "retry",
    "password_added",
    "identity_linked",
    "identity_unlinked",
    "identity_signed_up",
    "account_locked",
    "account_unlocked",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Audit {
    pub user: Option<String>,
    /// Client address; None for Headla's own work.
    pub ip: Option<String>,
    /// The client's `User-Agent` (browser or device); None for Headla's own work.
    pub agent: Option<String>,
    pub action: String,
    pub collection: String,
    /// None = the id the repository creates (new items).
    pub item: Option<String>,
    /// The request's reference (`x-request-id`).
    pub request: Option<String>,
    /// Changed fields of an item before the change (JSON object); None = not recorded.
    pub before: Option<Value>,
    /// The same fields after the change.
    pub after: Option<Value>,
    /// The whole row of an item after the change, kept as a revision in the same transaction (None: no revision).
    pub snapshot: Option<Value>,
    /// Jobs, links and the event stored in the same transaction as the change.
    pub attach: Attachments,
}

impl Audit {
    pub fn new(caller: &Caller, action: &str, collection: &str, item: impl Into<String>) -> Audit {
        Audit {
            user: caller
                .user
                .clone()
                .or_else(|| caller.token.as_ref().map(|t| format!("token:{t}"))),
            ip: caller.ip.clone(),
            agent: caller.agent.as_deref().map(kept_agent),
            action: action.into(),
            collection: collection.into(),
            item: Some(item.into()),
            request: caller.request.as_deref().map(kept_request_id),
            before: None,
            after: None,
            snapshot: None,
            attach: Attachments::default(),
        }
    }

    /// For a row whose id the database assigns.
    pub fn new_item(caller: &Caller, action: &str, collection: &str) -> Audit {
        Audit {
            item: None,
            ..Audit::new(caller, action, collection, "")
        }
    }

    /// Store `job` in the outbox with the change, so it is queued if and only if the change commits.
    pub fn queue(&mut self, job: PendingJob) {
        self.attach.jobs.push(job);
    }

    /// Store `link` with the change.
    pub fn store_link(&mut self, link: NewLink) {
        self.attach.links.push(link);
    }

    /// Record that this change is the event `name`; the relay turns it into the jobs the rules
    /// of that event ask for.
    pub fn announce(&mut self, name: &str) {
        self.attach.event = Some(name.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // No closer test: this file had none; the entry takes the caller's client, cut to a fixed length.
    #[test]
    fn an_entry_keeps_the_callers_client_but_only_its_first_300_characters() {
        let caller = Caller {
            agent: Some("é".repeat(400)),
            ..Caller::anon()
        };
        let kept = Audit::new(&caller, "login", "users", "u1").agent;
        assert_eq!(kept.map(|a| a.chars().count()), Some(300));
        assert_eq!(Audit::new(&Caller::anon(), "create", "a", "1").agent, None);
    }

    // Closest test: `an_entry_keeps_the_callers_client_but_only_its_first_300_characters` (the same guard for another text of the client);
    // a failure of one says nothing of the other.
    #[test]
    fn an_entry_keeps_only_the_first_64_characters_of_the_requests_reference() {
        let kept = |id: &str| {
            let caller = Caller {
                request: Some(id.into()),
                ..Caller::anon()
            };
            let item = Audit::new_item(&caller, "create", "articles").request;
            let entry = Audit::new(&caller, "login_failed", "users", "").request;
            assert_eq!(item, entry);
            entry.unwrap_or_default()
        };
        assert_eq!(kept(&"é".repeat(100 * 1024)), "é".repeat(64));
        assert_eq!(kept("req-42"), "req-42");
        assert_eq!(
            Audit::new(&Caller::anon(), "create", "a", "1").request,
            None
        );
    }
}
