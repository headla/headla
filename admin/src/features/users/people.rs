//! The people of the project as a field that holds the id of a person sees them (issue #393): the user picker offers them, and
//! the `user-name` format shows a person's name in a list. They are read once for the signed-in person and kept while that
//! person stays signed in, so a page of fifty rows asks once. A change to the people made here (`forget`) reads them again, and a
//! failed read is tried again when the next picker opens or when the person asks for it. A person without the grant on users knows
//! only themself: they are not asked for (issue #1554), and a refusal (`PERMISSION_DENIED`) says the same; any other failure (the network, a broken answer) is said as a failure,
//! never shown as a wrong name.

use super::api as users_api;
use crate::api::Refused;
use crate::app::state::{AppState, Rights};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_wire::users::{Me, User};

/// What the admin knows of the people.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum People {
    /// Being read.
    #[default]
    Loading,
    /// The people the signed-in person may see.
    Ready(Vec<User>),
    /// They could not be read: the message says why.
    Failed(String),
}

/// What the answer of `/users` leads to: the people, or asking who the signed-in person is (no grant on users).
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Done(People),
    AskMe,
}

/// The answer of `/users` read: only a refusal for lack of the grant falls back to the signed-in person.
pub fn settle(all: Result<Vec<User>, Refused>) -> Next {
    match all {
        Ok(people) => Next::Done(People::Ready(people)),
        Err(r) if r.code == "PERMISSION_DENIED" => Next::AskMe,
        Err(r) => Next::Done(People::Failed(r.message)),
    }
}

/// The signed-in person as the only one known, or the failure to read them.
pub fn from_me(me: Result<Me, Refused>) -> People {
    match me {
        Ok(me) => People::Ready(vec![me.user]),
        Err(refused) => People::Failed(refused.message),
    }
}

/// The name a person is shown by: their first and last name, or their email when they have no name. When neither says anything, "No name"
/// for one whose names may be read, and "someone you cannot see" for one whose names may not (issue #1142).
pub fn name_of(person: &User) -> String {
    let named = person.first_name.is_some() || person.last_name.is_some();
    person.name().unwrap_or_else(|| match named {
        true => t!("users-users-no-name"),
        false => t!("users-picker-someone-else"),
    })
}

/// The address a person is listed by, or their name when the address may not be read.
pub fn address_of(person: &User) -> String {
    match person.address() {
        "" => name_of(person),
        address => address.to_string(),
    }
}

/// Who the id `id` is, for a line that says who did something: how they are listed, or "someone you cannot see" for one the list does not hold:
/// an id names nobody (issue #1936). The empty list of a person who may read nobody holds no one (issue #1957).
pub fn called(users: &[User], id: &str) -> String {
    let found = users.iter().find(|u| u.id == id);
    found.map_or_else(|| t!("users-picker-someone-else"), address_of)
}

/// The words a value is shown with: the person's name, "someone you cannot see" for an id the people do not hold, and nothing
/// while they are read or when they could not be (the caller shows its own state then, never the id).
pub fn name_for(people: &People, id: &str) -> Option<String> {
    let id = id.trim();
    match people {
        People::Ready(_) if id.is_empty() => None,
        People::Ready(all) => Some(
            all.iter()
                .find(|p| p.id == id)
                .map_or_else(|| t!("users-picker-someone-else"), name_of),
        ),
        People::Loading | People::Failed(_) => None,
    }
}

/// Who the id `id` is and what tells them from everybody else (issue #1936): their name with their email, which no two people share, or with the
/// id when the email may not be read or the people do not hold them; the id alone while the people are read or when they could not be. Each is set
/// apart, so an Arabic page does not turn the parts of an id or an email around.
pub fn told_apart(people: &People, id: &str) -> (Option<String>, String) {
    let id = id.trim();
    let found = match people {
        People::Ready(all) => all.iter().find(|p| p.id == id),
        People::Loading | People::Failed(_) => None,
    };
    let mark = match found.map(User::address) {
        None | Some("") => id,
        Some(address) => address,
    };
    let name = name_for(people, id).filter(|name| name != mark);
    (name.map(|name| isolate(&name)), isolate(mark))
}

/// The people as they are kept: for which signed-in person (their id), after which `forget`, and what is known.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Kept {
    pub key: String,
    pub asked: u32,
    pub people: People,
}

/// Must the people be read (again) for the signed-in person `key` after `asked` forgets? Yes for another person or after a
/// `forget`, and after a failure when a picker is newly opened (`mounting`): an effect that runs again on its own never retries,
/// so a lasting failure is not asked in a loop.
pub fn wants_read(kept: &Kept, key: &str, asked: u32, mounting: bool) -> bool {
    if key.is_empty() {
        return false;
    }
    let failed = matches!(kept.people, People::Failed(_));
    kept.key != key || kept.asked != asked || (failed && mounting)
}

/// The people kept for the signed-in person.
static KEPT: GlobalSignal<Kept> = Signal::global(Kept::default);
/// How many times the people were dropped (`forget`): each picker that shows them reads them again.
static ASKED: GlobalSignal<u32> = Signal::global(|| 0);

/// Drop the people kept, so they are read again: after a person is added, changed or removed, or when a failed read is retried.
pub fn forget() {
    *ASKED.write() += 1;
}

async fn read(st: AppState) -> People {
    if !Rights::reads(&st, "headla:users") {
        return from_me(users_api::me(st).await);
    }
    match settle(users_api::listed(st).await) {
        Next::Done(people) => people,
        Next::AskMe => from_me(users_api::me(st).await),
    }
}

/// The people, read once for the signed-in person (again when another person signs in, after `forget`, and after a failed read
/// when a picker opens).
pub fn use_people() -> People {
    let st = use_context::<AppState>();
    let mounting = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(true)));
    use_effect(move || {
        let key = st
            .me
            .read()
            .as_ref()
            .map(|m| m.user.id.clone())
            .unwrap_or_default();
        let asked = *ASKED.read();
        if !wants_read(&KEPT.peek(), &key, asked, mounting.replace(false)) {
            return;
        }
        start_read(key, asked, read(st));
    });
    KEPT.read().people.clone()
}

/// Keep the people `Loading` for `key` after `asked` forgets, and keep what `read` gives when it ends, unless a newer read
/// started meanwhile. The read is not tied to the picker or cell that started it (issue #498): cut short when that one leaves
/// the page, it would keep the people `Loading`, which `wants_read` never reads again, for the rest of the session.
fn start_read(key: String, asked: u32, read: impl std::future::Future<Output = People> + 'static) {
    *KEPT.write() = Kept {
        key: key.clone(),
        asked,
        people: People::Loading,
    };
    dioxus::core::spawn_forever(async move {
        let people = read.await;
        let current = KEPT.peek().key == key && KEPT.peek().asked == asked;
        if current {
            *KEPT.write() = Kept { key, asked, people };
        }
    });
}

/// The name of a person as it is known now, without reading (the full text of a table cell).
pub fn known_name(id: &str) -> Option<String> {
    name_for(&KEPT.peek().people, id)
}

/// A person's name in a table cell (the `user-name` format), with their email when asked: nothing while the people are read or
/// when they could not be.
#[component]
pub fn UserName(id: String, #[props(default)] show_email: bool) -> Element {
    let people = use_people();
    let name = name_for(&people, &id).unwrap_or_default();
    let email = match (&people, show_email) {
        (People::Ready(all), true) => all
            .iter()
            .find(|p| p.id == id.trim())
            .map(|p| p.address().to_string())
            .filter(|e| *e != name)
            .unwrap_or_default(),
        _ => String::new(),
    };
    rsx! {
        span { class: "user-name", "{name}"
            if !email.is_empty() { " " span { class: "dimmed", "{email}" } }
        }
    }
}

/// A person in a value that is about to go live: never blank, and never the same as another person (`told_apart`).
#[component]
pub fn UserToldApart(id: String) -> Element {
    let (name, mark) = told_apart(&use_people(), &id);
    rsx! {
        span { class: "user-name",
            if let Some(name) = name { "{name} " }
            span { class: "dimmed", "{mark}" }
        }
    }
}

#[cfg(test)]
pub(crate) fn person(id: &str, first: &str, last: &str, email: &str) -> User {
    User {
        id: id.into(),
        email: Some(email.into()),
        first_name: Some(first.into()),
        last_name: Some(last.into()),
        roles: Some(vec![]),
        status: Some("active".into()),
        last_access: Some(None),
        time_zone: None,
        locked_until: None,
    }
}

#[cfg(test)]
#[path = "people_tests.rs"]
mod tests;
