//! The right panel on a user's page: this person's account at a glance.

use crate::components::Loader;
use crate::features::access::{api as access_api, role_called};
use crate::features::activity::api as activity_api;
use crate::features::users::api as users_api;
use crate::i18n::t;
use crate::i18n::{dates, env, isolate};
use activity_api::Filter;
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::activity::Entry;
use headla_wire::users::User;

use crate::app::state::{use_fresh, AppState, Rights};

/// "Administrator, Editor" for the role ids a user holds.
fn role_names(user: &User, roles: &[Role]) -> String {
    let held = user.held();
    let mut names: Vec<String> = held.iter().map(|id| role_called(roles, id)).collect();
    // Several roles that are not shown are said once.
    names.dedup();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

/// When the person was created, from the log's `create` entry for them.
fn created_at(entries: &[Entry]) -> String {
    entries
        .iter()
        .find(|e| e.action == "create")
        .and_then(|e| dates::time(&e.timestamp, &env()))
        .map_or_else(|| "—".into(), |when| isolate(&when))
}

/// The last sign-in as a time, or "Never" (in the language of the admin).
fn last_sign_in(user: &User) -> String {
    user.last_sign_in()
        .and_then(|s| dates::time(s, &env()))
        .map_or_else(|| t!("common-never").to_string(), |when| isolate(&when))
}

/// The panel's lines: (label, value). A field the signed-in person may not read has no line (issue #1142), nor have the roles when they
/// may not read roles (`roles` is none, issue #1759).
fn facts(user: &User, roles: Option<&[Role]>, log: &[Entry]) -> Vec<(String, String)> {
    let held = user.roles.as_ref().and(roles);
    let roles = held.map(|all| role_names(user, all));
    let last = user.last_access.as_ref().map(|_| last_sign_in(user));
    let mut out: Vec<(String, String)> = [
        (t!("common-email"), user.email.clone()),
        (t!("common-status"), user.status.clone()),
        (t!("common-roles"), roles),
        (t!("common-created"), Some(created_at(log))),
        (t!("common-last-sign-in"), last),
    ]
    .into_iter()
    .filter_map(|(label, value)| Some((label, value?)))
    .collect();
    if let Some(until) = user.locked_until.as_deref() {
        let when = isolate(&dates::time(until, &env()).unwrap_or_else(|| until.to_string()));
        out.push((t!("users-users-locked-until"), when));
    }
    out
}

/// The person, the roles to name theirs (none when they may not or could not be read, issue #1802) and the entries of the log about them (their id is the item), oldest first.
async fn load(st: AppState, id: String) -> Result<(User, Option<Vec<Role>>, Vec<Entry>), String> {
    let user = users_api::one(st, &id).await?;
    let roles = match access_api::named(&st) {
        true => access_api::needed_roles(st).await.ok(),
        false => None,
    };
    let filter = Filter {
        collection: "users".into(),
        item: id,
        ..Default::default()
    };
    let log = activity_api::page(st, 50, 0, Some("id".into()), &filter);
    let mine = Rights::ask(st, "headla:activity", log).await;
    Ok((user, roles, mine.unwrap_or_default()))
}

#[component]
pub fn UserAside(id: String) -> Element {
    let data = use_fresh(move |st| load(st, id.clone()));
    let body = match &*data.read() {
        None => rsx! { Loader {} },
        Some(Err(_)) => {
            rsx! { p { class: "dimmed", {t!("users-panel-this-person-s-details-are")} } }
        }
        Some(Ok((user, roles, mine))) => {
            let facts = facts(user, roles.as_deref(), mine);
            rsx! {
                dl { class: "kv aside-kv",
                    for (label, value) in facts {
                        dt { key: "{label}-k", "{label}" }
                        dd { "{value}" }
                    }
                }
            }
        }
    };
    rsx! {
        section { class: "aside-section", "data-testid": "aside-user",
            h3 { class: "aside-heading", {t!("users-panel-this-person")} }
            {body}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(roles: &[&str], last_access: Option<&str>) -> User {
        User {
            email: Some("a@b.c".into()),
            status: Some("active".into()),
            roles: Some(roles.iter().map(|r| r.to_string()).collect()),
            last_access: Some(last_access.map(String::from)),
            ..User::default()
        }
    }

    #[test]
    fn the_panel_lists_account_facts_in_order() {
        let all = facts(&person(&[], None), Some(&[]), &[]);
        let labels: Vec<&str> = all.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            ["Email", "Status", "Roles", "Created", "Last sign-in"]
        );
        // Issue #1142: what may not be read has no line, so nobody is said to have no role or to have never signed in.
        let bare = facts(&User::default(), Some(&[]), &[]);
        assert_eq!(bare, [("Created".to_string(), "—".to_string())]);
        // Issue #1759: roles nobody can name have no line either.
        let unnamed = facts(&person(&["r1"], None), None, &[]);
        assert!(unnamed.len() == 4 && unnamed.iter().all(|(l, _)| l != "Roles"));
    }

    #[test]
    fn roles_read_by_name_or_none() {
        let roles = vec![Role {
            id: "r1".into(),
            key: None,
            name: "Editor".into(),
            ..Role::default()
        }];
        assert_eq!(
            role_names(&person(&["r1", "r9"], None), &roles),
            "Editor, Not shown"
        );
        // Issue #1574: roles that may not be read are said once, never by their ids.
        assert_eq!(role_names(&person(&["r1", "r9"], None), &[]), "Not shown");
        assert_eq!(role_names(&person(&[], None), &roles), "none");
    }

    #[test]
    fn created_comes_from_the_create_entry() {
        let entry = |action: &str, timestamp: &str| Entry {
            id: 1,
            action: action.into(),
            user: None,
            timestamp: timestamp.into(),
            collection: "users".into(),
            item: "u".into(),
            ip_address: None,
            user_agent: None,
            request_id: None,
            before: None,
            after: None,
        };
        let log = vec![
            entry("login", "2026-11-26T08:00:00Z"),
            entry("create", "2026-11-25T09:17:59.1+00:00"),
        ];
        assert_eq!(created_at(&log), "25 Nov 2026 at 09:17 UTC");
        assert_eq!(created_at(&[]), "—");
    }

    #[test]
    fn last_sign_in_is_a_time_or_never() {
        assert_eq!(
            last_sign_in(&person(&[], Some("2026-11-25T09:17:59Z"))),
            "25 Nov 2026 at 09:17 UTC"
        );
        assert_eq!(last_sign_in(&person(&[], None)), "Never");
    }

    // Extends `last_sign_in_is_a_time_or_never` (issue #1938): in a language written from right to left a time is set apart from
    // the words around it, in this panel and in the shared `log_time` of the other panels; "Never" stays plain.
    #[test]
    fn in_arabic_a_time_is_isolated_and_never_is_plain() {
        crate::i18n::set_language("ar");
        let seen = last_sign_in(&person(&[], Some("2026-11-25T09:17:59Z")));
        let logged = crate::components::log_time("2026-11-25T09:17:59Z");
        let never = last_sign_in(&person(&[], None));
        crate::i18n::set_language("en");
        for text in [&seen, &logged] {
            assert!(
                text.starts_with('\u{2068}') && text.ends_with('\u{2069}'),
                "{text}"
            );
        }
        assert!(!never.contains('\u{2068}'), "{never}");
        assert_eq!(
            crate::components::log_time("2026-11-25T09:17:59Z"),
            "25 Nov 2026 at 09:17 UTC"
        );
    }
}
