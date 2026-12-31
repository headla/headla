//! Inviting by email: the account waits as "invited", the person gets a one-time
//! link and chooses their own password; the administrator never types one.

use super::*;
use crate::auth::Origin;
use crate::testing::{actions, grant, role, services, Fakes};
use crate::Services;

fn snapshot() -> Snapshot {
    Snapshot {
        roles: vec![role("admin", true), role("editor", false)],
        grants: vec![grant("editor", "headla:users", "insert", "allow")],
        user_roles: vec![UserRole {
            user_id: "e".into(),
            role_id: "editor".into(),
        }],
        ..Default::default()
    }
}

fn invite(email: &str) -> Invite {
    Invite {
        email: email.into(),
        first_name: "Ivy".into(),
        last_name: String::new(),
        roles: vec!["editor".into()],
    }
}

fn from() -> Origin {
    Origin {
        ip: Some("1.2.3.4".into()),
        request: None,
        user_agent: None,
    }
}

fn secret_of(f: &Fakes) -> String {
    f.outbox
        .last_link("invite")
        .unwrap_or_default()
        .rsplit("token=")
        .next()
        .unwrap_or("")
        .to_string()
}

async fn invited() -> (Services, Fakes, String) {
    let (s, f) = services(snapshot());
    let id = s
        .users
        .invite(invite("Ivy@Example.com"), &Caller::system(None))
        .await;
    (s, f, id.unwrap_or_default())
}

#[tokio::test]
async fn an_invite_makes_an_invited_account_and_queues_the_email_with_the_link() {
    let (s, f, id) = invited().await;
    let user = s
        .users
        .find(&id)
        .await
        .map(|u| (u.user.email, u.user.status, u.roles));
    assert_eq!(
        user,
        Ok((
            "ivy@example.com".into(),
            "invited".into(),
            vec!["editor".into()]
        ))
    );
    assert_eq!(
        f.outbox.queued(),
        vec![("ivy@example.com".to_string(), "invite".to_string())]
    );
    let mail = f.outbox.first();
    assert_eq!(mail.vars.get("name").map(String::as_str), Some("Ivy"));
    assert_eq!(mail.vars.get("minutes").map(String::as_str), Some("60"));
    let link = &mail.vars["link"];
    assert!(link.contains("/admin/set-password#token="), "{link}");
    assert_eq!(actions(&f.log), vec![format!("invite users {id}")]);
}

/// The closest test is `an_invite_makes_an_invited_account_and_queues_the_email_with_the_link`, which invites with the one role there is; it
/// cannot show a role that was not chosen, so this one has three roles and chooses one (issue #318).
#[tokio::test]
async fn an_invite_gives_exactly_the_roles_that_were_chosen_and_no_more() {
    let mut snap = snapshot();
    snap.roles.push(role("writer", false));
    let (s, _f) = services(snap);
    let who = |roles: &[&str]| Invite {
        roles: roles.iter().map(|r| r.to_string()).collect(),
        ..invite("one@example.com")
    };
    let id = s
        .users
        .invite(who(&["writer"]), &Caller::system(None))
        .await
        .unwrap_or_default();
    let held = s.users.find(&id).await.map(|u| u.roles);
    assert_eq!(held, Ok(vec!["writer".to_string()]));
    let none = s
        .users
        .invite(
            Invite {
                email: "two@example.com".into(),
                ..who(&[])
            },
            &Caller::system(None),
        )
        .await
        .unwrap_or_default();
    assert_eq!(s.users.find(&none).await.map(|u| u.roles), Ok(vec![]));
    let unknown = s
        .users
        .invite(
            Invite {
                email: "three@example.com".into(),
                ..who(&["nobody"])
            },
            &Caller::system(None),
        )
        .await;
    assert!(unknown.is_err(), "a role that does not exist is refused");
}

#[tokio::test]
async fn an_invited_person_cannot_sign_in_until_they_choose_a_password_from_the_link() {
    let (s, f, _id) = invited().await;
    let early = s
        .auth
        .login("ivy@example.com", "anything at all 1", from())
        .await;
    assert_eq!(early.err(), Some(ApiError::InvalidCredentials));
    let secret = secret_of(&f);
    assert_eq!(
        s.auth
            .set_password(&secret, "my own password 1", from())
            .await,
        Ok(())
    );
    assert_eq!(
        s.auth
            .set_password(&secret, "my own password 1", from())
            .await,
        Err(ApiError::InvalidToken),
        "the link works once"
    );
    assert!(s
        .auth
        .login("ivy@example.com", "my own password 1", from())
        .await
        .is_ok());
    let status = s.users.find(&_id).await.map(|u| u.user.status);
    assert_eq!(status, Ok("active".to_string()));
    // Only an invite link makes an account active: a reset link used by someone who is "invited" again leaves them so.
    let _ = s.auth.request_reset("ivy@example.com", from()).await;
    let reset = reset_secret_of(&f);
    set_status(&f, &_id, "invited");
    let set = s
        .auth
        .set_password(&reset, "my next password 2", from())
        .await;
    assert_eq!(set, Ok(()));
    let status = s.users.find(&_id).await.map(|u| u.user.status);
    assert_eq!(status, Ok("invited".to_string()));
}

/// The closest test is `an_invited_person_cannot_sign_in_until_they_choose_a_password_from_the_link`, which ends with
/// the account active; a suspension before the link is used is its own case, so it cannot be added there.
#[tokio::test]
async fn an_invite_link_does_not_make_a_suspended_account_active() {
    let (s, f, id) = invited().await;
    set_status(&f, &id, "suspended");
    let set = s
        .auth
        .set_password(&secret_of(&f), "my own password 1", from())
        .await;
    assert_eq!(set, Ok(()));
    let status = s.users.find(&id).await.map(|u| u.user.status);
    assert_eq!(status, Ok("suspended".to_string()));
}

/// The secret in the last reset link.
fn reset_secret_of(f: &Fakes) -> String {
    let link = f.outbox.last_link("reset").unwrap_or_default();
    link.rsplit("token=").next().unwrap_or("").to_string()
}

/// Give the stored person `id` the status `status`, as an administrator's change would.
fn set_status(f: &Fakes, id: &str, status: &str) {
    if let Ok(mut users) = f.users.users.lock() {
        users
            .iter_mut()
            .filter(|u| u.id == id)
            .for_each(|u| u.status = status.into());
    }
}

#[tokio::test]
async fn an_expired_invite_link_is_refused_and_a_resent_one_works() {
    let (s, f, id) = invited().await;
    let old = secret_of(&f);
    f.one_time.expire_all();
    assert_eq!(
        s.auth.set_password(&old, "my own password 1", from()).await,
        Err(ApiError::InvalidToken)
    );
    assert_eq!(
        s.users.resend_invite(&id, &Caller::system(None)).await,
        Ok(())
    );
    let fresh = secret_of(&f);
    assert_ne!(old, fresh);
    assert_eq!(
        s.auth
            .set_password(&fresh, "my own password 1", from())
            .await,
        Ok(())
    );
}

#[tokio::test]
async fn an_invite_needs_the_grant_a_known_role_and_a_free_address() {
    let (s, f) = services(snapshot());
    let nobody = s.users.invite(invite("a@b.co"), &Caller::anon()).await;
    assert_eq!(nobody, Err(ApiError::Forbidden));
    let mut bad_role = invite("a@b.co");
    bad_role.roles = vec!["ghost".into()];
    assert!(s
        .users
        .invite(bad_role, &Caller::system(None))
        .await
        .is_err());
    let bad_email = s
        .users
        .invite(invite("nobody"), &Caller::system(None))
        .await;
    assert!(bad_email.is_err());
    assert!(s
        .users
        .invite(invite("a@b.co"), &Caller::system(None))
        .await
        .is_ok());
    let twice = s
        .users
        .invite(invite("A@B.co"), &Caller::system(None))
        .await;
    assert!(matches!(twice, Err(ApiError::NotUnique(_))), "{twice:?}");
    assert_eq!(f.outbox.queued().len(), 1);
}

#[tokio::test]
async fn without_email_there_is_no_invite_and_no_account_is_made() {
    let (s, f) = services(snapshot());
    f.outbox.set_ready(false);
    let refused = s
        .users
        .invite(invite("a@b.co"), &Caller::system(None))
        .await;
    assert!(matches!(refused, Err(ApiError::Conflict(_))), "{refused:?}");
    assert_eq!(
        s.users
            .list(&[], &Caller::system(None))
            .await
            .map(|l| l.len()),
        Ok(0)
    );
}

#[tokio::test]
async fn only_someone_who_has_not_accepted_gets_a_new_invite() {
    let (s, f, id) = invited().await;
    let sys = Caller::system(None);
    let _ = s
        .auth
        .set_password(&secret_of(&f), "my own password 1", from())
        .await;
    let accepted = s.users.resend_invite(&id, &sys).await;
    assert!(
        matches!(accepted, Err(ApiError::Conflict(_))),
        "{accepted:?}"
    );
    assert_eq!(
        s.users.resend_invite("nobody", &sys).await,
        Err(ApiError::Forbidden)
    );
    // The person accepts after the service read them and before the new link is stored (issue #1409).
    set_status(&f, &id, "invited");
    let sent = f.outbox.queued().len();
    if let Ok(mut other) = f.users.meanwhile.lock() {
        *other = Some(Box::new(|u| u.status = "active".into()));
    }
    let beside = s.users.resend_invite(&id, &sys).await;
    assert_eq!(beside, Err(ApiError::conflict(INVITE_ACCEPTED)));
    assert_eq!(f.outbox.queued().len(), sent, "no message is queued");
}
