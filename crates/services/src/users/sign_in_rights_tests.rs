//! Who may change what a person signs in with (issue #1114): the password, the email address, the two-factor sign-in and the invite
//! link need the right to every role of the person, the right that giving the role asks for (issue #1092).
//!
//! The closest tests are those of `role_rights_tests.rs`, whose project these use: they change the roles of a person and never what the
//! person signs in with, and that file would pass 300 lines with these. `administrator_account_tests.rs` is about administrators only.

use super::role_rights_tests::project;
use super::*;
use crate::auth::{Origin, Proof};
use crate::testing::{actions, signed_in, user, Fakes};
use crate::Services;

const PASSWORD: &str = "open sesame please";

fn origin() -> Origin {
    Origin {
        ip: Some("10.0.0.1".into()),
        request: None,
        user_agent: None,
    }
}

/// The project of `role_rights_tests` with `h`, who holds only `editor`, and `t`, who holds three roles. Everyone can sign in with
/// [`PASSWORD`] and has two-factor sign-in on, except the managers `m` and `r`; `<id>-invited` has the roles of `<id>` and has not
/// accepted the invite.
async fn people() -> (Services, Fakes) {
    let (s, f) = project();
    f.users.add(user("h", "h@example.com"), &["editor"]);
    let three = ["editor", "author", "blocked"];
    f.users.add(user("t", "t@example.com"), &three);
    for (id, roles) in [
        ("w", &["author"][..]),
        ("d", &["editor", "blocked"]),
        ("h", &["editor"]),
        ("t", &three),
    ] {
        let id = format!("{id}-invited");
        let mut invited = user(&id, &format!("{id}@example.com"));
        invited.status = "invited".into();
        f.users.add(invited, roles);
    }
    let hash = hash_password(PASSWORD).await.unwrap_or_default();
    if let Ok(mut all) = f.users.users.lock() {
        for u in all.iter_mut() {
            u.password_hash = hash.clone();
            u.email_verified = true;
            u.totp_enabled = !["m", "r"].contains(&u.id.as_str());
        }
    }
    (s, f)
}

fn new_password() -> UserPatch {
    UserPatch {
        password: Some("another long password 7".into()),
        ..Default::default()
    }
}

fn new_email(id: &str) -> UserPatch {
    UserPatch {
        email: Some(format!("{id}-elsewhere@example.com")),
        ..Default::default()
    }
}

/// What the manager `who` is answered when they take each of the four ways into the account of `id`: a new password, a new address,
/// the two-factor sign-in turned off, and the invite sent again.
async fn every_way(s: &Services, who: &str, id: &str) -> [Result<(), ApiError>; 4] {
    let who = signed_in(s, &format!("{who}@example.com"), PASSWORD, origin()).await;
    let proof = Proof {
        password: PASSWORD,
        code: "",
    };
    [
        s.users.update(id, &new_password(), &who).await.map(|_| ()),
        s.users.update(id, &new_email(id), &who).await.map(|_| ()),
        s.two_factor.reset(id, (&who, proof)).await,
        s.users.resend_invite(&format!("{id}-invited"), &who).await,
    ]
}

/// The refusal of a person who holds the role `name`, which the caller has no right to: it names both ways to that right (issue #1193).
fn no_right_to(name: &str) -> Result<(), ApiError> {
    Err(ApiError::ForbiddenBecause(format!(
        "You can't change what a person with the role \"{name}\" signs in with, because you neither hold that role yourself nor have the right to change roles."
    )))
}

/// What `id` signs in with: the address, the hash of the password and whether two-factor sign-in is on.
async fn signs_in_with(s: &Services, id: &str) -> Option<(String, String, bool)> {
    let u = s.users.find(id).await.ok()?.user;
    Some((u.email, u.password_hash, u.totp_enabled))
}

/// The manager `m` is refused every way into the account of `id`, for the role `role`, and nothing changes.
async fn refused_for(id: &str, role: &str) {
    let (s, f) = people().await;
    let before = signs_in_with(&s, id).await;
    assert!(before.is_some(), "{id} is there");
    let refusal = no_right_to(role);
    let all = [refusal.clone(), refusal.clone(), refusal.clone(), refusal];
    assert_eq!(every_way(&s, "m", id).await, all, "{id}");
    assert_eq!(signs_in_with(&s, id).await, before, "{id} is as before");
    assert_eq!(f.outbox.queued().len(), 0, "no link is sent");
    let written = actions(&f.log);
    let about = format!(" users {id}");
    assert!(
        !written.iter().any(|a| a.contains(&about)),
        "nothing is written about {id}: {written:?}"
    );
}

/// The manager `who` may take every way into the account of `id`.
async fn allowed_for(who: &str, id: &str) {
    let (s, f) = people().await;
    let before = signs_in_with(&s, id).await;
    let answers = every_way(&s, who, id).await;
    assert_eq!(answers, [Ok(()), Ok(()), Ok(()), Ok(())], "{who} {id}");
    let after = signs_in_with(&s, id).await.unwrap_or_default();
    assert_eq!(after.0, format!("{id}-elsewhere@example.com"));
    assert_ne!(Some(after.1), before.map(|b| b.1), "a new password");
    assert!(!after.2, "two-factor sign-in is off");
    let verified = s.users.find(id).await.map(|u| u.user.email_verified);
    assert_eq!(verified, Ok(false), "the new address is not confirmed yet");
    assert_eq!(f.outbox.queued().len(), 1, "the invite is sent again");
}

#[tokio::test]
async fn a_user_manager_without_the_role_cannot_change_what_a_person_signs_in_with() {
    refused_for("w", "author").await;
}

#[tokio::test]
async fn the_refusal_comes_before_the_values_are_checked() {
    let (s, _f) = people().await;
    let m = signed_in(&s, "m@example.com", PASSWORD, origin()).await;
    for (password, email) in [(Some("short"), None), (None, Some("no address"))] {
        let change = UserPatch {
            password: password.map(String::from),
            email: email.map(String::from),
            ..Default::default()
        };
        let answer = s.users.update("w", &change, &m).await.map(|_| ());
        assert_eq!(answer, no_right_to("author"));
    }
}

#[tokio::test]
async fn one_role_the_manager_does_not_hold_is_enough_to_refuse() {
    // `m` holds `editor` and not `blocked`; of the roles of `t` they hold the first, and the answer names the next one.
    refused_for("d", "blocked").await;
    refused_for("t", "author").await;
}

#[tokio::test]
async fn a_user_manager_who_holds_the_role_changes_what_a_person_signs_in_with() {
    allowed_for("m", "h").await;
}

#[tokio::test]
async fn a_user_manager_who_may_change_roles_changes_what_a_person_signs_in_with() {
    allowed_for("r", "w").await;
    allowed_for("r", "d").await;
}

#[tokio::test]
async fn what_gives_no_way_in_needs_no_right_to_the_role() {
    let (s, _f) = people().await;
    let m = signed_in(&s, "m@example.com", PASSWORD, origin()).await;
    // The page of a person sends every field: the address as it is changes nothing.
    let renamed = UserPatch {
        first_name: Some("Wim".into()),
        email: Some("W@Example.com".into()),
        ..Default::default()
    };
    assert!(s.users.update("w", &renamed, &m).await.is_ok());
    let after = s.users.find("w").await.map(|u| u.user);
    let after = after.map(|u| (u.first_name, u.email_verified));
    assert_eq!(after, Ok(("Wim".to_string(), true)));
    let suspended = UserPatch {
        status: Some("suspended".into()),
        ..Default::default()
    };
    assert_eq!(s.users.unlock("w", &m).await, Ok(()));
    let ended = s.sessions.end_all("w", (&m, Proof::default())).await;
    assert_eq!(ended.map(|_| ()), Ok(()));
    assert!(s.users.update("w", &suspended, &m).await.is_ok());
}
