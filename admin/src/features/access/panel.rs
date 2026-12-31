//! The right panel of a role's page (issue #351): the facts of the role (its members, kind and two-factor rule) and when it was
//! made and last changed, by whom, from the log of changes (a fresh demo keeps the entries that made its roles). A time the log does
//! not hold (retention) or the reader may not read, and a person the reader may not look up, say "Unknown", never "Never"; the other
//! facts still show (issue #423).

use crate::app::state::{use_fresh, AppState};
use crate::components::{facts_panel, load_failed, log_time};
use crate::features::access::api as access_api;
use crate::features::access::pages::roles::role_list::members_text;
use crate::features::activity::api as activity_api;
use crate::features::activity::{who, Logged};
use crate::features::users::api as users_api;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::users::User;

/// What the panel reads of one role.
#[derive(Clone, PartialEq, Default)]
pub struct RoleFacts {
    pub role: Role,
    /// The log's `create` entry of the role.
    pub created: Logged,
    /// The newest entry of the role, its grants, its row policies or its members.
    pub changed: Logged,
    /// The people, to name who made a change; None when the list could not be read.
    pub users: Option<Vec<User>>,
}

/// The facts of the role with this id: the role itself (`GET /roles/{id}`), then what the log and the list of people tell.
async fn load(st: AppState, id: String) -> Result<RoleFacts, String> {
    let role = access_api::one(st, &id).await?;
    Ok(RoleFacts {
        created: Logged::ask(st, activity_api::latest_change(st, "roles", &id, "create")).await,
        changed: Logged::ask(st, activity_api::latest_of_role(st, &id)).await,
        users: users_api::known(st).await,
        role,
    })
}

/// The time of a log entry, one short line; "Unknown" when the log does not hold it or may not be read.
fn time_of(logged: &Logged, when: &impl Fn(&str) -> String) -> String {
    match logged {
        Logged::At(e) => when(&e.timestamp),
        _ => t!("shell-panel-unknown"),
    }
}

/// Who made the last change: an email, "an API token", "a removed user", or "Unknown" when that cannot be told.
fn changed_by(f: &RoleFacts) -> String {
    match &f.changed {
        Logged::At(e) => e
            .user
            .as_deref()
            .map_or_else(|| t!("shell-panel-unknown"), |u| who(f.users.as_deref(), u)),
        _ => t!("shell-panel-unknown"),
    }
}

/// The rows of the panel: who has the role, whether the role is built in, the two-factor rule, when the role was created and last
/// changed (the newest entry of the role, its grants, its row policies or its members; its making counts) and by whom, each one
/// short line as in the panel of the settings. `when` formats a time of the log.
pub fn rows(f: &RoleFacts, when: impl Fn(&str) -> String) -> Vec<(String, String)> {
    vec![
        (
            t!("common-members"),
            members_text(&f.role.id, f.role.users.len()),
        ),
        (t!("access-roles-built-in"), yes_no(f.role.built_in)),
        (
            t!("access-roles-require-two-factor"),
            yes_no(f.role.require_two_factor),
        ),
        (t!("common-created"), time_of(&f.created, &when)),
        (t!("shell-panel-last-changed"), time_of(&f.changed, &when)),
        (t!("shell-panel-changed-by"), changed_by(f)),
    ]
}

/// "Yes" or "No" for a fact that is either.
fn yes_no(on: bool) -> String {
    if on {
        t!("common-yes")
    } else {
        t!("common-no")
    }
}

/// The panel of the role page `id`. A failed load says so in words; the error itself goes to the console, not the page.
#[component]
pub fn RolePanel(id: String) -> Element {
    let data = use_fresh(move |st| load(st, id.clone()));
    let shown = facts_panel(data.read().as_ref(), failed, |f| {
        (f.role.name.clone(), rows(f, log_time))
    });
    shown
}

/// What the panel says when the role could not be loaded; the error goes to the console.
fn failed(err: &str) -> String {
    load_failed("role-panel", err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_wire::activity::Entry;

    const CHANGED: &str = "2026-12-02T16:35:00.000Z";

    fn role(built_in: bool, two_factor: bool) -> Role {
        Role {
            id: "editor".into(),
            name: "Editor".into(),
            built_in,
            require_two_factor: two_factor,
            users: vec!["u1".into(), "u2".into()],
            ..Role::default()
        }
    }

    fn value(rows: &[(String, String)], label: &str) -> String {
        rows.iter()
            .find(|r| r.0 == label)
            .map(|r| r.1.clone())
            .unwrap_or_else(|| format!("no row {label}"))
    }

    #[test]
    fn a_custom_role_shows_its_count_its_rules_and_its_times_and_no_id_or_description() {
        let f = RoleFacts {
            role: role(false, true),
            created: Logged::Never,
            changed: Logged::Never,
            users: Some(vec![]),
        };
        let rows = rows(&f, |s| s.to_string());
        assert_eq!(value(&rows, &t!("common-members")), "2 members");
        assert_eq!(value(&rows, &t!("access-roles-built-in")), t!("common-no"));
        assert_eq!(
            value(&rows, &t!("access-roles-require-two-factor")),
            t!("common-yes")
        );
        // Issue #423: a role the log holds nothing about says "Unknown" for both times, not "Never" beside "Unknown".
        assert_eq!(
            value(&rows, &t!("common-created")),
            t!("shell-panel-unknown")
        );
        assert_eq!(
            value(&rows, &t!("shell-panel-last-changed")),
            t!("shell-panel-unknown")
        );
        assert_eq!(rows.len(), 6);
        assert!(rows
            .iter()
            .all(|r| r.0 != t!("access-roles-id") && r.0 != t!("access-roles-description")));
    }

    #[test]
    fn a_built_in_role_is_said_to_be_built_in_and_not_to_need_two_factor() {
        let f = RoleFacts {
            role: role(true, false),
            ..RoleFacts::default()
        };
        let rows = rows(&f, |s| s.to_string());
        assert_eq!(value(&rows, &t!("access-roles-built-in")), t!("common-yes"));
        assert_eq!(
            value(&rows, &t!("access-roles-require-two-factor")),
            t!("common-no")
        );
    }

    #[test]
    fn a_failed_load_says_so_in_words_and_never_shows_the_error() {
        // Review of issue #423: the panel showed the raw error of the server.
        let said = failed("403 Forbidden: no access to headla:roles");
        assert_eq!(said, t!("shell-panel-load-failed"));
        assert!(!said.contains("403") && !said.contains("headla:roles"));
    }

    fn entry(collection: &str, action: &str, user: &str) -> Entry {
        Entry {
            id: 1,
            action: action.into(),
            user: Some(user.into()),
            timestamp: "2026-12-02T16:35:00.000Z".into(),
            collection: collection.into(),
            item: "editor".into(),
            ip_address: None,
            user_agent: None,
            request_id: None,
            before: None,
            after: None,
        }
    }

    #[test]
    fn the_built_in_role_of_all_visitors_says_so_instead_of_zero_members() {
        // Issue #423: the list says "All visitors"; the panel said "0".
        let f = RoleFacts {
            role: Role {
                id: headla_core::ANON_ROLE.into(),
                built_in: true,
                ..Role::default()
            },
            ..RoleFacts::default()
        };
        assert_eq!(
            value(&rows(&f, |s| s.to_string()), &t!("common-members")),
            "All visitors"
        );
    }

    #[test]
    fn the_newest_entry_is_the_last_change_and_the_making_of_the_role_counts() {
        let with = |changed: Logged| RoleFacts {
            role: role(false, false),
            created: Logged::At(Box::new(entry("roles", "create", "u1"))),
            changed,
            users: Some(vec![]),
        };
        let at = |f: &RoleFacts, label: &str| value(&rows(f, |s| format!("at {s}")), label);
        // Issue #423: the times are one short line each, and who made the last change has a row of its own (as in the settings).
        let time = format!("at {CHANGED}");
        let grant = with(Logged::At(Box::new(entry("grants", "update", "u1"))));
        assert_eq!(at(&grant, &t!("shell-panel-last-changed")), time);
        assert_eq!(
            at(&grant, &t!("shell-panel-changed-by")),
            t!("shell-panel-removed-user")
        );
        let made = with(Logged::At(Box::new(entry("roles", "create", "u1"))));
        assert_eq!(at(&made, &t!("shell-panel-last-changed")), time);
        assert_eq!(at(&made, &t!("common-created")), time);
        let refused = with(Logged::Unknown);
        assert_eq!(
            at(&refused, &t!("shell-panel-last-changed")),
            t!("shell-panel-unknown")
        );
        assert_eq!(
            at(&refused, &t!("shell-panel-changed-by")),
            t!("shell-panel-unknown")
        );
    }

    #[test]
    fn a_reader_without_the_log_or_the_people_sees_unknown_and_the_other_facts() {
        // Issue #423: a refused log replaced the whole panel by the error, and a refused list of people made every author removed.
        let f = RoleFacts {
            role: role(false, true),
            created: Logged::Unknown,
            changed: Logged::At(Box::new(entry("grants", "update", "u1"))),
            users: None,
        };
        let rows = rows(&f, |s| s.to_string());
        assert_eq!(value(&rows, &t!("common-created")), "Unknown");
        assert_eq!(
            value(&rows, &t!("shell-panel-last-changed")),
            "2026-12-02T16:35:00.000Z"
        );
        assert_eq!(value(&rows, &t!("common-members")), "2 members");
        assert_eq!(value(&rows, &t!("shell-panel-changed-by")), "Unknown");
        assert!(rows.iter().all(|r| r.1 != t!("shell-panel-removed-user")));
    }
}
