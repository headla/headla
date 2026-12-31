//! A password link and the address it went to (issue #1205): the link works only while the account has that address. And a password
//! that is checked while another request changes what it is checked against (issue #1294): nothing of it is written.
//!
//! The closest test is `a_new_request_replaces_the_old_link` in `recovery_tests.rs`, whose old link is used up in the store, and that file has
//! no room for another case; here the link is still good and only the address of the account differs.

use crate::auth::Origin;
use crate::testing::{from, with_people, Fakes};
use crate::{Services, UserPatch};
use headla_core::*;
use headla_db::{Purpose, UserRepository};

const NEW: &str = "long enough 123";

/// What a refused link must leave as it is: address, whether it is verified, password, status and token version.
async fn stored(f: &Fakes, id: &str) -> (String, bool, String, String, i64) {
    let user = f.users.get(id).await.ok().flatten().unwrap_or_default();
    (
        user.email,
        user.email_verified,
        user.password_hash,
        user.status,
        user.token_version,
    )
}

const OLD: &str = "old password 1";
const PEOPLE: [(&str, &str, &str); 2] = [
    ("u1", "ann@example.com", "active"),
    ("u3", "ivy@example.com", "invited"),
];

/// Send Ann (`u1`) a reset link and Ivy (`u3`) an invite link; the secrets of both.
async fn two_links(s: &Services, f: &Fakes) -> [String; 2] {
    let asked = s.auth.request_reset("ann@example.com", from("8.8.9.1"));
    assert_eq!(asked.await, Ok(()));
    let invited = s.users.resend_invite("u3", &Caller::system(None)).await;
    assert_eq!(invited, Ok(()));
    ["reset", "invite"].map(|template| {
        let link = f.outbox.last_link(template).unwrap_or_default();
        link.rsplit("token=").next().unwrap_or_default().to_string()
    })
}

#[tokio::test]
async fn a_password_link_works_only_while_the_account_has_the_address_it_was_sent_to() {
    let (s, f) = with_people(OLD, &PEOPLE).await;
    let secrets = two_links(&s, &f).await;
    for (((id, sent_to, _), template), secret) in
        PEOPLE.into_iter().zip(["reset", "invite"]).zip(&secrets)
    {
        // Not by a save, which ends the open links: a link can also be stored at the same moment as the new address.
        let move_to = |email: &'static str| f.users.change(id, |u| u.email = email.into());
        move_to("moved@example.com");
        let before = stored(&f, id).await;
        // A weak password gets the same answer: the link is refused before the rules look at the account.
        for password in [NEW, "short"] {
            let used = s.auth.set_password(secret, password, from("8.8.9.2"));
            assert_eq!(used.await, Err(ApiError::InvalidToken), "{template}");
        }
        assert_eq!(stored(&f, id).await, before, "{template}: nothing stored");
        // The refusal does not use the link up: with the address back it works, and proves that address.
        move_to(sent_to);
        let used = s.auth.set_password(secret, NEW, from("8.8.9.3"));
        assert_eq!(used.await, Ok(()), "{template}");
        let (email, verified, ..) = stored(&f, id).await;
        assert_eq!((email.as_str(), verified), (sent_to, true), "{template}");
    }
}

/// Closest test: the one above, whose links stay open while the address changes beside them; here a save changes the person.
#[tokio::test]
async fn a_new_password_or_a_new_address_ends_the_open_links_and_a_new_name_does_not() {
    type Set = fn(&mut UserPatch, &str);
    let ends: [Set; 2] = [
        |p, _| p.password = Some("set by the administrator 2".into()),
        |p, id| p.email = Some(format!("{id}.moved@example.com")),
    ];
    for (i, end) in ends.into_iter().enumerate() {
        let (s, f) = with_people(OLD, &PEOPLE).await;
        let secrets = two_links(&s, &f).await;
        for ((id, sent_to, _), secret) in PEOPLE.into_iter().zip(&secrets) {
            let save = |set: Set| {
                let mut patch = UserPatch::default();
                set(&mut patch, id);
                let s = &s;
                async move {
                    let saved = s.users.update(id, &patch, &Caller::system(None)).await;
                    assert!(saved.is_ok(), "{id}: {:?}", saved.err());
                }
            };
            save(|p, _| p.first_name = Some("Anna".into())).await;
            // An open link reaches the password rules, which do not use it up.
            let weak = s.auth.set_password(secret, "short", from("8.8.9.4")).await;
            assert!(matches!(weak, Err(ApiError::Invalid(_))), "{id}: {weak:?}");
            save(end).await;
            // Even with the address it went to.
            f.users.change(id, |u| u.email = sent_to.into());
            let before = stored(&f, id).await;
            let used = s.auth.set_password(secret, NEW, from("8.8.9.5")).await;
            assert_eq!(used, Err(ApiError::InvalidToken), "{id}, save {i}");
            assert_eq!(stored(&f, id).await, before, "{id}, save {i}");
        }
    }
}

/// The entries of the activity list, the messages and the sessions.
fn written(f: &Fakes) -> [usize; 3] {
    let sessions = f.sessions.sessions.lock().map(|all| all.len());
    let entries = f.log.lock().map(|all| all.len());
    let messages = f.outbox.queued().len();
    [
        entries.unwrap_or_default(),
        messages,
        sessions.unwrap_or_default(),
    ]
}

/// Closest test: the first one, whose address changes before the link is looked at; here everything was checked when it changes.
#[tokio::test]
async fn a_password_whose_basis_changed_after_the_check_leaves_nothing_behind() {
    let (s, f) = with_people(OLD, &PEOPLE).await;
    let [reset, invite] = two_links(&s, &f).await;
    let signed_in = s.auth.login("ann@example.com", OLD, from("8.8.9.6")).await;
    assert!(signed_in.is_ok(), "{:?}", signed_in.err());
    let ann = Caller {
        user: Some("u1".into()),
        session: Some("s1".into()),
        ..Caller::anon()
    };
    let ticket = s.auth.one_time.ticket("u1", Purpose::Fresh, "github").await;
    let ticket = ticket.unwrap_or_default();
    let not_current = ApiError::field("current_password", "That is not your current password.");
    let has_one = "Your account has a password already: change it from your profile.";
    for (what, id, refusal) in [
        ("reset link", "u1", ApiError::InvalidToken),
        ("invite link", "u3", ApiError::InvalidToken),
        ("own password", "u1", not_current),
        ("first password", "u1", ApiError::conflict(has_one)),
    ] {
        if what == "first password" {
            f.users.change("u1", |u| u.password_hash.clear());
        }
        if let Ok(mut meanwhile) = f.users.meanwhile.lock() {
            *meanwhile = Some(Box::new(move |u: &mut User| match what {
                "reset link" | "invite link" => u.email = format!("{}.new@example.com", u.id),
                _ => u.password_hash = format!("set during the {what}"),
            }));
        }
        let (before, (_, _, _, status, version)) = (written(&f), stored(&f, id).await);
        let origin: Origin = from("8.8.9.7");
        let answer = match what {
            "reset link" => s.auth.set_password(&reset, NEW, origin).await,
            "invite link" => s.auth.set_password(&invite, NEW, origin).await,
            "own password" => s.auth.change_password(&ann, OLD, NEW).await.map(|_| ()),
            _ => s.auth.add_password(&ann, &ticket, NEW).await,
        };
        assert_eq!(answer, Err(refusal), "{what}");
        assert_eq!(written(&f), before, "{what}: entries, messages, sessions");
        let (email, _, hash, now, raised) = stored(&f, id).await;
        assert_eq!((now, raised), (status, version), "{what}");
        let works = crate::auth::verify_password(NEW, &hash).await;
        assert_eq!(works, Ok(false), "{what}");
        let other = if what.ends_with("link") { email } else { hash };
        let set = [
            format!("{id}.new@example.com"),
            format!("set during the {what}"),
        ];
        assert!(
            set.contains(&other),
            "{what}: the other change stays: {other}"
        );
    }
}
