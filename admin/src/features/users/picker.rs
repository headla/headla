//! Choosing a person for a field that holds the id of a user (issue #393): the shared select, with a search box that finds a person
//! by name or email. Each choice shows the name, with the email under it; the field stores the id. A caller who may not list the
//! people (no grant on users) is offered themself, and an id the list does not hold is named as a person they cannot see, never
//! shown as its id.

use super::people::{forget, name_of, use_people, People};
use crate::components::{Opt, Select};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_wire::users::User;

/// The choices for a value: the active people (`everyone`: every account) by name, the email under it, in the order of their names.
/// Someone whose status the signed-in person may not read is offered too: nothing says they are not active (issue #1142).
/// The person the field holds is always offered, and an id the list does not hold is named as someone the caller cannot see.
pub fn choices(people: &[User], value: &str, everyone: bool) -> Vec<Opt> {
    let value = value.trim();
    let mut sorted: Vec<&User> = people
        .iter()
        .filter(|p| everyone || p.status.as_deref().is_none_or(|s| s == "active") || p.id == value)
        .collect();
    sorted.sort_by_key(|p| name_of(p).to_lowercase());
    let mut out: Vec<Opt> = sorted
        .into_iter()
        .map(|p| {
            let name = name_of(p);
            let under = Some(p.address()).filter(|a| *a != name).unwrap_or_default();
            Opt::new(&p.id, name).described(under)
        })
        .collect();
    if !value.is_empty() && !people.iter().any(|p| p.id == value) {
        out.push(Opt::new(value, t!("users-picker-someone-else")));
    }
    out
}

/// The choices while the people are read or could not be: only the value held, named by the state (never by its id), and the
/// message of a failure.
fn waiting(people: &People, value: &str) -> (Vec<Opt>, Option<String>) {
    let held = |label: String| match value.trim() {
        "" => vec![],
        id => vec![Opt::new(id, label)],
    };
    match people {
        People::Failed(message) => (
            held(t!("users-picker-someone-else")),
            Some(t!("users-picker-failed", message = isolate(message))),
        ),
        _ => (held(t!("users-picker-loading")), None),
    }
}

/// The person a field holds, chosen from the people found by name or email. `testid` names the field: the select is `{testid}`,
/// its button `{testid}-input` (the label of the field is for it). `given` replaces the people of the API (the components gallery).
#[component]
pub fn UserPicker(
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    label: String,
    #[props(default)] disabled: bool,
    #[props(default)] required: bool,
    #[props(default)] given: Option<Vec<(String, String)>>,
    /// Offer every account, not only the active people.
    #[props(default)]
    everyone: bool,
) -> Element {
    let people = use_people();
    let (options, failed) = match (given, &people) {
        (Some(pairs), _) => (Opt::pairs(&pairs), None),
        (None, People::Ready(all)) => (choices(all, &value, everyone), None),
        (None, other) => waiting(other, &value),
    };
    let placeholder = match required {
        true => t!("users-picker-choose-a-person"),
        false => t!("users-picker-nobody"),
    };
    let error_id = format!("{testid}-people-error");
    rsx! {
        Select {
            id: "{testid}-input", value, options, onchange, testid: "{testid}", aria_label: "{label}",
            searchable: Some(true), clearable: !required, disabled: disabled || failed.is_some(), placeholder,
        }
        if let Some(text) = failed {
            div { class: "user-picker-failed",
                p { id: "{error_id}", class: "field-error", role: "alert", "data-testid": "{error_id}", "{text}" }
                // A read that failed is asked again on request (issue #393 review): the picker does not stay disabled.
                button { r#type: "button", class: "btn btn-sm", "data-testid": "{testid}-people-retry",
                    "aria-describedby": "{error_id}", onclick: move |_| forget(), {t!("users-picker-retry")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::features::users::people::person;

    // The closest test is `relation_choices::tests::the_signed_in_persons_own_item_is_offered_first`; it cannot be extended because
    // it orders the items of a collection, and these are the people of the users, with their email as a second line (issue #393).
    #[test]
    fn a_person_is_offered_by_name_with_the_email_under_it_and_an_unknown_id_is_never_shown() {
        let people = [
            person("u-2", "Mara", "Lindqvist", "author@example.com"),
            person("u-1", "Erin", "Editor", "editor@example.com"),
            person("u-3", " ", "", "nameless@example.com"),
        ];
        let got = choices(&people, "u-2", false);
        let rows: Vec<(&str, &str, &str)> = got
            .iter()
            .map(|o| (o.value.as_str(), o.label.as_str(), o.description.as_str()))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("u-1", "Erin Editor", "editor@example.com"),
                ("u-2", "Mara Lindqvist", "author@example.com"),
                ("u-3", "nameless@example.com", ""),
            ]
        );
        let unknown = choices(&people, "0190c5a0-0000-7000-8000-000000000000", false);
        let last = unknown.last().map(|o| o.label.clone()).unwrap_or_default();
        assert_eq!(last, t!("users-picker-someone-else"));
        assert!(!last.contains("0190c5a0"), "the id is never the name");
        assert_eq!(
            choices(&people, "", false).len(),
            3,
            "an empty field adds nothing"
        );
        // While the people are read, the held id is named by that state; when they could not be read, the failure is said.
        let (loading, none) = waiting(&People::Loading, "u-7");
        assert_eq!(
            loading.iter().map(|o| o.label.clone()).collect::<Vec<_>>(),
            vec![t!("users-picker-loading")]
        );
        assert_eq!(none, None);
        let (held, said) = waiting(&People::Failed("Network down".into()), "u-7");
        assert!(
            held.iter().all(|o| !o.label.contains("u-7")),
            "the id is never the name"
        );
        assert!(said.is_some_and(|m| m.contains("Network down")));
        assert!(waiting(&People::Loading, "").0.is_empty());
    }

    // Closest test: `a_person_is_offered_by_name_with_the_email_under_it_and_an_unknown_id_is_never_shown`, which is near 50 lines and
    // whose people show every field.
    #[test]
    fn the_person_picker_of_a_relation_field_follows_the_list() {
        // Issue #1142: the answer of `GET /users` to someone who may read only some fields of people.
        let offered = |answer: serde_json::Value| -> Vec<(String, String)> {
            let people: Vec<User> = serde_json::from_value(answer).unwrap();
            let all = choices(&people, "", false).into_iter();
            all.map(|o| (o.label, o.description)).collect()
        };
        let pair = |name: &str, under: &str| (name.to_string(), under.to_string());
        let names = serde_json::json!([{"id": "u-1", "first_name": "Erin", "last_name": "Editor"}]);
        assert_eq!(
            offered(names),
            [pair("Erin Editor", "")],
            "no address under the name"
        );
        let emails = serde_json::json!([{"id": "u-1", "email": "erin@example.com"}]);
        assert_eq!(offered(emails), [pair("erin@example.com", "")]);
        let empty = serde_json::json!([{"id": "u-1", "first_name": "", "last_name": ""}]);
        assert_eq!(offered(empty), [pair("No name", "")]);
        let ids = serde_json::json!([{"id": "u-1"}]);
        assert_eq!(
            offered(ids),
            [pair("Someone you cannot see", "")],
            "never the id"
        );
    }

    #[test]
    fn only_active_people_are_offered_unless_the_field_offers_everyone_and_the_one_held_always_stays(
    ) {
        let mut gone = person("u-9", "Sam", "Suspended", "sam@example.com");
        gone.status = Some("suspended".into());
        let people = [person("u-1", "Erin", "Editor", "editor@example.com"), gone];
        let values = |value: &str, everyone: bool| -> Vec<String> {
            choices(&people, value, everyone)
                .into_iter()
                .map(|o| o.value)
                .collect()
        };
        assert_eq!(values("", false), vec!["u-1"]);
        assert_eq!(values("", true), vec!["u-1", "u-9"]);
        assert_eq!(
            values("u-9", false),
            vec!["u-1", "u-9"],
            "the person held is named, not called someone else"
        );
        let held = choices(&people, "u-9", false);
        assert_eq!(held.last().map(|o| o.label.as_str()), Some("Sam Suspended"));
    }
}
