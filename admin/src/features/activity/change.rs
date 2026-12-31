//! Who made a change, in words, for a right panel, and what the log said about one change. The log or the list of people may be
//! closed to the person who reads the panel; the panel then says "Unknown" instead of a wrong fact.

use crate::app::state::{AppState, Rights};
use crate::i18n::t;
use headla_wire::activity::Entry;
use headla_wire::users::{email_or_name, User};
use std::future::Future;

/// What the log says about one change: it could not be read (no right to the log), it holds none, or this entry.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Logged {
    #[default]
    Unknown,
    Never,
    At(Box<Entry>),
}

impl Logged {
    /// What `read`, a read of the log, says; Unknown for a person who may not read the log, which is then not asked ([`Rights::ask`]).
    pub async fn ask(
        st: AppState,
        read: impl Future<Output = Result<Option<Entry>, String>>,
    ) -> Logged {
        match Rights::ask(st, "headla:activity", read).await {
            Some(entry) => Logged::read(Ok(entry)),
            None => Logged::Unknown,
        }
    }

    /// The answer of a read of the log: a refused read is Unknown, not "never".
    pub fn read(answer: Result<Option<Entry>, String>) -> Logged {
        match answer {
            Ok(Some(e)) => Logged::At(Box::new(e)),
            Ok(None) => Logged::Never,
            Err(_) => Logged::Unknown,
        }
    }
}

/// Who made a change, in words: the person's email (their name when the email may not be read, issue #1142), "an API token" for a change made with a token, "a removed user" for a person
/// the list no longer holds, "Someone you cannot see" for one it holds whose email and names may not be read, and "Unknown" when the list of people could not be read (`users` None).
pub fn who(users: Option<&[User]>, user: &str) -> String {
    known_who(users, user).unwrap_or_else(|| t!("shell-panel-unknown"))
}

/// [`who`], None when it cannot be told.
fn known_who(users: Option<&[User]>, user: &str) -> Option<String> {
    if user.starts_with("token:") {
        return Some(t!("shell-panel-an-api-token"));
    }
    let users = users?;
    if users.iter().all(|u| u.id != user) {
        return Some(t!("shell-panel-removed-user"));
    }
    email_or_name(users, user).or_else(|| Some(crate::features::users::called(users, user)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(user: Option<&str>) -> Entry {
        Entry {
            id: 1,
            action: "update".into(),
            user: user.map(str::to_string),
            timestamp: "2026-12-02T16:35:00.000Z".into(),
            collection: "roles".into(),
            item: "editor".into(),
            ip_address: None,
            user_agent: None,
            request_id: None,
            before: None,
            after: None,
        }
    }

    #[test]
    fn a_change_names_its_time_and_the_person_who_made_it() {
        let users = vec![User {
            id: "u1".into(),
            email: Some("ana@example.com".into()),
            ..User::default()
        }];
        assert_eq!(who(Some(&users), "u1"), "ana@example.com");
        // Issue #1142: someone whose email may not be read is called by their name, and never a removed user.
        let mut hidden = User {
            id: "u1".into(),
            first_name: Some("Ana".into()),
            ..User::default()
        };
        assert_eq!(who(Some(&[hidden.clone()]), "u1"), "Ana");
        hidden.first_name = None;
        // Issue #1417: in the list, so never "Unknown": called as `users::called` calls them.
        assert_eq!(who(Some(&[hidden]), "u1"), "Someone you cannot see");
        assert_eq!(who(None, "u1"), "Unknown", "the list could not be read");
        assert_eq!(entry(Some("u1")).timestamp, "2026-12-02T16:35:00.000Z");
    }

    #[test]
    fn a_token_and_a_removed_person_are_not_shown_by_their_ids() {
        assert!(!who(Some(&[]), "token:abc123").contains("abc123"));
        assert!(!who(Some(&[]), "gone-user").contains("gone-user"));
    }

    #[test]
    fn a_list_of_people_that_could_not_be_read_calls_nobody_removed() {
        // Issue #423: an empty list stood in for a refused one, so every real author was "a removed user".
        assert_eq!(who(None, "u1"), "Unknown");
        assert_eq!(who(None, "token:abc"), "an API token");
    }

    #[test]
    fn a_log_that_could_not_be_read_is_unknown_and_an_empty_one_says_never() {
        assert_eq!(Logged::read(Err("403".into())), Logged::Unknown);
        assert_eq!(Logged::read(Ok(None)), Logged::Never);
        let found = Logged::read(Ok(Some(entry(None))));
        assert_eq!(found, Logged::At(Box::new(entry(None))));
    }
}
