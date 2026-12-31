//! Who may change the account of an administrator (issue #1093): only another administrator. The right to change people is not
//! enough for the email address, the password, the status, the sessions, the lock, the invite link or the removal.
//!
//! The closest tests are those of `users_tests.rs`: `the_last_superuser_stays` changes an administrator as the system and
//! `people_may_only_change_themselves` as a person with no right to change people. Neither has a person who holds that right and is no
//! administrator, which every case here needs. The reset of the second factor is in `auth/twofactor/reset_tests.rs`.

use super::*;
use crate::auth::{hash_password, Origin, Proof};
use crate::testing::{actions, grant, role, services, signed_in, user, Fakes};
use crate::Services;

const PASSWORD: &str = "open sesame please";

/// Mia changes people (role `people`) and holds `editor`, so she may change what an editor signs in with (issue #1114). Ada is an administrator, Ben is an editor and an administrator, Eve is an editor only and Ina
/// is an administrator who has not accepted the invite. Ada and Eve can sign in with [`PASSWORD`].
async fn office() -> (Services, Fakes) {
    let (s, f) = services(Snapshot {
        roles: vec![
            role("admin", true),
            role("editor", false),
            role("people", false),
        ],
        grants: ["select", "update", "delete"]
            .map(|privilege| grant("people", "headla:users", privilege, "allow"))
            .into(),
        user_roles: ["people", "editor"]
            .map(|role| UserRole {
                user_id: "mia".into(),
                role_id: role.into(),
            })
            .into(),
        ..Default::default()
    });
    let hash = hash_password(PASSWORD).await.unwrap_or_default();
    for (id, roles, status) in [
        ("mia", &["people", "editor"][..], "active"),
        ("ada", &["admin"], "active"),
        ("ben", &["editor", "admin"], "active"),
        ("eve", &["editor"], "active"),
        ("ina", &["admin"], "invited"),
    ] {
        let mut one = user(id, &format!("{id}@example.com"));
        one.status = status.into();
        one.email_verified = true;
        one.password_hash = hash.clone();
        f.users.add(one, roles);
    }
    (s, f)
}

fn mia() -> Caller {
    Caller {
        user: Some("mia".into()),
        roles: vec!["people".into(), "editor".into(), AUTHENTICATED_ROLE.into()],
        ..Caller::anon()
    }
}

fn ada() -> Caller {
    Caller::system(Some("ada".into()))
}

/// The refusal, which says why.
fn refusal() -> ApiError {
    ApiError::ForbiddenBecause(
        "Only an administrator can change the account of an administrator.".into(),
    )
}

fn new_password() -> UserPatch {
    UserPatch {
        password: Some("another long password 7".into()),
        ..Default::default()
    }
}

fn new_email() -> UserPatch {
    UserPatch {
        email: Some("elsewhere@example.com".into()),
        ..Default::default()
    }
}

fn suspended() -> UserPatch {
    UserPatch {
        status: Some("suspended".into()),
        ..Default::default()
    }
}

/// What a change of `id` by `who` answers, and whether the stored account is as it was.
async fn change(
    s: &Services,
    who: &Caller,
    id: &str,
    patch: UserPatch,
) -> (Result<(), ApiError>, bool) {
    let account = || async {
        let found = s.users.find(id).await.map(|p| p.user);
        found.map(|u| (u.email, u.password_hash, u.status, u.first_name))
    };
    let before = account().await;
    let answer = s.users.update(id, &patch, who).await.map(|_| ());
    (answer, account().await == before)
}

#[tokio::test]
async fn a_user_manager_cannot_set_the_password_of_an_administrator() {
    let (s, f) = office().await;
    let answer = change(&s, &mia(), "ada", new_password()).await;
    assert_eq!(answer, (Err(refusal()), true));
    assert_eq!(actions(&f.log), Vec::<String>::new(), "nothing is written");
}

#[tokio::test]
async fn a_user_manager_cannot_change_the_email_or_status_of_an_administrator() {
    let (s, f) = office().await;
    for patch in [new_email(), suspended()] {
        let answer = change(&s, &mia(), "ada", patch).await;
        assert_eq!(answer, (Err(refusal()), true));
    }
    assert_eq!(actions(&f.log), Vec::<String>::new(), "nothing is written");
    // The page of a person sends every field: the address and the status as they are change nothing, so a new name goes through.
    let renamed = UserPatch {
        first_name: Some("Adele".into()),
        email: Some("Ada@Example.com".into()),
        status: Some("active".into()),
        ..Default::default()
    };
    assert_eq!(change(&s, &mia(), "ada", renamed).await, (Ok(()), false));
}

/// Issue #1129. The closest tests are the two above. They send values that would be saved, and each looks at one kind of change; here
/// each value breaks a rule of its own, and the same value is sent for a person who is no administrator to show the rule's answer.
#[tokio::test]
async fn a_user_manager_is_refused_before_the_values_for_an_administrator_are_checked() {
    let (s, f) = office().await;
    let weak = UserPatch {
        password: Some("short".into()),
        ..Default::default()
    };
    let malformed = UserPatch {
        email: Some("no address".into()),
        ..Default::default()
    };
    let unknown = UserPatch {
        status: Some("nowhere".into()),
        ..Default::default()
    };
    // An unknown role alone (issue #1232) and beside a new password.
    let nobody = UserPatch {
        roles: Some(vec!["nobody".into()]),
        ..Default::default()
    };
    let beside = UserPatch {
        roles: nobody.roles.clone(),
        ..new_password()
    };
    for patch in [&weak, &malformed, &unknown, &nobody, &beside] {
        let answer = change(&s, &mia(), "ada", patch.clone()).await;
        assert_eq!(answer, (Err(refusal()), true));
        // A person who is no administrator: the value is what is wrong.
        let (answer, unchanged) = change(&s, &mia(), "eve", patch.clone()).await;
        let why = answer.expect_err("the value is refused");
        assert!(unchanged && why != refusal(), "{why:?}");
    }
    // An administrator may change the account, so the answer is about the role.
    let missing = ApiError::invalid_payload("Role \"nobody\" doesn't exist.");
    let answer = change(&s, &ada(), "ben", nobody).await;
    assert_eq!(answer, (Err(missing), true));
    assert_eq!(actions(&f.log), Vec::<String>::new(), "nothing is written");
}

#[tokio::test]
async fn a_user_manager_cannot_delete_an_administrator() {
    let (s, f) = office().await;
    assert_eq!(s.users.delete("ada", &mia()).await, Err(refusal()));
    assert!(
        s.users.find("ada").await.is_ok(),
        "the person is still there"
    );
    assert_eq!(actions(&f.log), Vec::<String>::new(), "nothing is written");
}

#[tokio::test]
async fn a_user_manager_cannot_end_the_sessions_of_an_administrator() {
    let (s, _f) = office().await;
    let from = || Origin {
        ip: Some("10.0.0.1".into()),
        request: None,
        user_agent: None,
    };
    let ada = signed_in(&s, "ada@example.com", PASSWORD, from()).await;
    let eve = signed_in(&s, "eve@example.com", PASSWORD, from()).await;
    let session = |who: &Caller| who.session.clone().unwrap_or_default();
    let none = Proof::default;
    let one = s
        .sessions
        .end("ada", &session(&ada), (&mia(), none()))
        .await;
    assert_eq!(one, Err(refusal()));
    let all = s.sessions.end_all("ada", (&mia(), none())).await;
    assert_eq!(all, Err(refusal()));
    // Reading the list needs only the right to see people, and shows that the session goes on.
    let left = s.sessions.list_for("ada", &mia()).await;
    assert_eq!(left.map(|l| l.len()), Ok(1));
    let other = s
        .sessions
        .end("eve", &session(&eve), (&mia(), none()))
        .await;
    assert_eq!(other, Ok(()), "a person who is no administrator");
}

#[tokio::test]
async fn a_user_manager_cannot_change_the_other_roles_of_an_administrator() {
    let (s, _f) = office().await;
    let origin = Origin {
        ip: Some("10.0.0.1".into()),
        request: None,
        user_agent: None,
    };
    signed_in(&s, "ada@example.com", PASSWORD, origin).await;
    let roles = |names: &[&str]| UserPatch {
        roles: Some(names.iter().map(|r| r.to_string()).collect()),
        ..Default::default()
    };
    // Mia holds `people`, so she may give it; a new role set would end every session of Ada.
    let more = roles(&["admin", "people"]);
    let given = s.users.update("ada", &more, &mia()).await;
    assert_eq!(given.map(|_| ()), Err(refusal()));
    let held = s.users.find("ada").await.map(|p| p.roles);
    assert_eq!(held, Ok(vec!["admin".to_string()]));
    let left = s.sessions.list_for("ada", &mia()).await;
    assert_eq!(left.map(|l| l.len()), Ok(1), "the session goes on");
    // The same roles are no change, and a person who is no administrator gets the role.
    let same = s.users.update("ada", &roles(&["admin"]), &mia()).await;
    assert_eq!(same.map(|_| ()), Ok(()));
    let more = roles(&["editor", "people"]);
    let eve = s.users.update("eve", &more, &mia()).await;
    assert_eq!(eve.map(|_| ()), Ok(()));
}

#[tokio::test]
async fn a_user_manager_cannot_unlock_an_administrator_or_send_the_invite_again() {
    let (s, f) = office().await;
    assert_eq!(s.users.unlock("ada", &mia()).await, Err(refusal()));
    assert_eq!(s.users.resend_invite("ina", &mia()).await, Err(refusal()));
    assert_eq!(f.outbox.queued().len(), 0, "no link is sent");
    assert_eq!(s.users.unlock("eve", &mia()).await, Ok(()));
    assert_eq!(s.users.resend_invite("ina", &ada()).await, Ok(()));
}

#[tokio::test]
async fn a_user_manager_still_changes_a_person_without_an_administrator_role() {
    let (s, _f) = office().await;
    let verified = || async { s.users.find("eve").await.map(|p| p.user.email_verified) };
    let same_email = UserPatch {
        email: Some("Eve@Example.com".into()),
        ..Default::default()
    };
    assert_eq!(change(&s, &mia(), "eve", same_email).await, (Ok(()), true));
    assert_eq!(verified().await, Ok(true), "the address is the same");
    for patch in [new_password(), new_email(), suspended()] {
        let answer = change(&s, &mia(), "eve", patch).await;
        assert_eq!(answer, (Ok(()), false));
    }
    assert_eq!(verified().await, Ok(false), "a new address is not verified");
    assert_eq!(s.users.delete("eve", &mia()).await, Ok(()));
}

#[tokio::test]
async fn an_administrator_changes_another_administrator() {
    let (s, _f) = office().await;
    for patch in [new_password(), new_email(), suspended()] {
        let answer = change(&s, &ada(), "ben", patch).await;
        assert_eq!(answer, (Ok(()), false));
    }
    assert_eq!(s.users.delete("ben", &ada()).await, Ok(()));
}

#[tokio::test]
async fn an_administrator_role_given_by_a_second_role_counts() {
    let (s, _f) = office().await;
    let answer = change(&s, &mia(), "ben", new_password()).await;
    assert_eq!(answer, (Err(refusal()), true));
    assert_eq!(s.users.delete("ben", &mia()).await, Err(refusal()));
}
