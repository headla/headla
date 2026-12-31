//! What the users pages do: save, remove.

use super::refusal::{said_of, Said};
use super::UserDraft;
use crate::api::Refused;
use crate::app::state::AppState;
use crate::components::data_table::Table;
use crate::features::users;
use crate::features::users::api as users_api;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::users::{NewUser, User, UserChange};

/// What a new user is made from: with a password, or (an invite) without one, for the person to choose.
fn new_user(d: &UserDraft) -> NewUser {
    NewUser {
        email: d.email.clone(),
        password: (!d.invite).then(|| d.password.clone()),
        first_name: d.first.clone(),
        last_name: d.last.clone(),
        roles: d.roles.clone(),
    }
}

/// What changes in a user who exists: the fields that differ from the person the form was filled from, and the password when one was typed.
/// A person who may change some fields only is refused for every other field a change names, also with the value it has (issue #1141).
/// A field that was hidden from the person who saves is never named (its box was not there, issue #1142).
fn change_of(d: &UserDraft) -> UserChange {
    let before = d.stored.as_ref();
    let new = |field: &str, now: &String, was: fn(&User) -> &str| {
        let changed = before.map(was) != Some(now.as_str());
        (changed && !d.hides(field)).then(|| now.clone())
    };
    let same_roles = before.is_some_and(|u| {
        u.held().len() == d.roles.len() && u.held().iter().all(|r| d.roles.contains(r))
    });
    UserChange {
        email: new("email", &d.email, User::address),
        password: (!d.password.is_empty()).then(|| d.password.clone()),
        first_name: new("first_name", &d.first, |u| {
            u.first_name.as_deref().unwrap_or_default()
        }),
        last_name: new("last_name", &d.last, |u| {
            u.last_name.as_deref().unwrap_or_default()
        }),
        roles: (!same_roles && !d.hides("roles")).then(|| d.roles.clone()),
        status: new("status", &d.status, User::state),
    }
}

/// Make the call the draft asks for: the person as stored after it.
async fn write(st: AppState, d: &UserDraft) -> Result<User, Refused> {
    match (&d.id, d.invite) {
        (None, true) => users_api::invite(st, &new_user(d))
            .await
            .map_err(Refused::plain),
        (None, false) => users_api::create(st, &new_user(d))
            .await
            .map_err(Refused::plain),
        (Some(id), _) => users_api::change_refused(st, id, &change_of(d)).await,
    }
}

/// Save the draft; a refusal is read against the person the form was filled from (issue #508). The form goes on from the answer, with what
/// was typed while the save was on its way (issue #1257).
pub fn save(st: AppState, mut draft: Signal<Option<UserDraft>>, mut error: Signal<Option<Said>>) {
    let Some(d) = draft() else { return };
    error.set(None);
    spawn(async move {
        let new = d.id.is_none();
        match write(st, &d).await {
            Ok(saved) => {
                let said = if new && d.invite {
                    t!("users-users-invite-sent")
                } else {
                    t!("users-users-user-saved")
                };
                st.notify(said, false);
                if new {
                    // A new user: go to their page.
                    return st.replace(Route::Users(users::Route::User(saved.id)));
                }
                if let Some(x) = draft.write().as_mut() {
                    *x = x.over(&d, &saved);
                }
                st.bump();
            }
            Err(r) => error.set(Some(said_of(&r, d.stored.as_ref(), &d))),
        }
    });
}

/// Send the invite link again to someone who has not accepted yet.
pub fn resend_invite(st: AppState, id: String) {
    spawn(async move {
        match users_api::resend_invite(st, &id).await {
            Ok(_) => st.notify(t!("users-users-invite-sent-again"), false),
            Err(e) => st.notify(e, true),
        }
    });
}

/// Lift the account lock of a user (the owner can also sign in again by resetting the password).
pub fn unlock(st: AppState, id: String) {
    spawn(async move {
        match users_api::unlock(st, &id).await {
            Ok(_) => {
                st.notify(t!("users-users-account-unlocked"), false);
                st.bump();
            }
            Err(e) => st.notify(e, true),
        }
    });
}

/// Remove the user the confirmation asked about, then go back to the list.
pub fn remove(st: AppState, mut confirm: Signal<Option<String>>) {
    let Some(id) = confirm() else { return };
    confirm.set(None);
    spawn(async move {
        match users_api::remove(st, &id).await {
            Ok(_) => {
                st.notify(t!("users-users-user-deleted"), false);
                st.bump();
                st.navigate(Route::Users(users::Route::List));
            }
            Err(e) => st.notify(e, true),
        }
    });
}

/// Delete the selected users one by one; say how many went.
pub fn delete_many(st: AppState, table: Table, mut ids: Signal<Vec<String>>) {
    let list = ids();
    ids.set(vec![]);
    spawn(async move {
        let (mut done, mut last_error) = (0, None);
        for id in &list {
            match users_api::remove(st, id).await {
                Ok(_) => done += 1,
                Err(e) => last_error = Some(e),
            }
        }
        let mut selection = table.selection;
        selection.write().clear();
        if done > 0 {
            st.notify(t!("users-users-deleted", count = done), false);
            st.bump();
        }
        if let Some(e) = last_error {
            st.notify(e, true);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::super::rows::draft_of;
    use super::*;
    use serde_json::json;

    fn draft() -> UserDraft {
        UserDraft {
            email: "a@b.c".into(),
            first: "Ada".into(),
            password: "a long enough password".into(),
            roles: vec!["editor".into()],
            status: "active".into(),
            ..UserDraft::default()
        }
    }

    #[test]
    fn a_new_user_has_a_password_and_an_invite_has_none() {
        assert_eq!(
            new_user(&draft()).password.as_deref(),
            Some("a long enough password")
        );
        let invite = UserDraft {
            invite: true,
            ..draft()
        };
        let body = new_user(&invite);
        assert!(body.password.is_none(), "{body:?}");
        assert_eq!(body.roles, ["editor"]);
    }

    #[test]
    fn a_change_keeps_the_password_unless_one_was_typed() {
        let kept = UserDraft {
            password: String::new(),
            id: Some("u1".into()),
            ..draft()
        };
        let body = change_of(&kept);
        assert!(body.password.is_none(), "{body:?}");
        assert_eq!(body.status.as_deref(), Some("active"));
        assert_eq!(
            change_of(&draft()).password.as_deref(),
            Some("a long enough password")
        );
        // Issue #1142: a hidden field is left out, so a save never empties it.
        let hidden = UserDraft {
            hidden: vec!["email", "first_name", "last_name", "roles", "status"],
            ..kept
        };
        assert_eq!(change_of(&hidden), UserChange::default());
        assert_eq!(body.roles.as_deref(), Some(&["editor".to_string()][..]));
    }

    // The closest test is `a_change_keeps_the_password_unless_one_was_typed` above, which has no stored person to compare with.
    #[test]
    fn a_change_names_only_the_fields_that_differ_from_the_stored_person() {
        let before = User {
            id: "u1".into(),
            email: Some("a@b.c".into()),
            first_name: Some("Ada".into()),
            last_name: Some("Berg".into()),
            roles: Some(vec!["editor".into(), "author".into()]),
            status: Some("active".into()),
            ..User::default()
        };
        let same = UserDraft {
            roles: vec!["author".into(), "editor".into()],
            ..draft_of(&before)
        };
        let sent = |edit: fn(&mut UserDraft)| {
            let mut d = same.clone();
            edit(&mut d);
            serde_json::to_value(change_of(&d)).unwrap()
        };
        assert_eq!(sent(|_| ()), json!({}), "the same roles in another order");
        assert_eq!(
            sent(|d| d.email = "n@b.c".into()),
            json!({"email": "n@b.c"})
        );
        assert_eq!(sent(|d| d.first.clear()), json!({"first_name": ""}));
        assert_eq!(
            sent(|d| d.last = "Bergs".into()),
            json!({"last_name": "Bergs"})
        );
        let suspended = sent(|d| d.status = "suspended".into());
        assert_eq!(suspended, json!({"status": "suspended"}));
        let other = sent(|d| d.roles[0] = "other".into());
        assert_eq!(other, json!({"roles": ["other", "editor"]}));
        let fewer = sent(|d| d.roles.truncate(1));
        assert_eq!(fewer, json!({"roles": ["author"]}));
    }
}
