//! Signing in with a provider from an address the person's role may not be used from (issue #1255): they are refused before an
//! account or a linked identity is made for them, and before the use of a linked identity is recorded. With two-factor sign-in on, all
//! of this comes after the code (issue #1326).
//!
//! Closest tests: those of `network_tests.rs` (the address list of a role), whose setup this uses. They sign in with a password or
//! a token of a person who exists; `account_for` is private to the providers, so its test cannot be there. The same through the
//! router and PostgreSQL: `a_provider_sign_in_from_an_address_that_is_not_known_is_refused_and_recorded` in
//! `crates/server/tests/role_addresses.rs`, which the merge gate does not run for a change here.

use super::oidc::Verified;
use super::support_tests::{config, ISSUER};
use super::{Finished, ProviderConfig};
use crate::auth::network_tests::{refused, with_ann, INSIDE, OUTSIDE};
use crate::auth::twofactor::support::{enrolled, forget_step, now_code, PASSWORD};
use crate::testing::{actions, from, signed_in, Fakes};
use crate::Services;
use headla_core::{is_uuid, ApiError, ApiResult, Audit, Caller, User};

pub(super) const KEY: &str = "https://idp.example.com|new-1";

/// What the provider says of a person who has no account here.
pub(super) fn nia() -> Verified {
    Verified {
        issuer: ISSUER.into(),
        subject: "new-1".into(),
        email: Some("new@example.com".into()),
        email_verified: true,
        name: Some("Nia van Dam".into()),
        amr: vec![],
    }
}

/// Is `made` the account of [`nia`]: an id, their address and names, active and with no password?
fn is_nia(made: &User) -> bool {
    let names = (made.first_name.as_str(), made.last_name.as_str());
    let active = made.status == "active" && made.email_verified && !made.has_password();
    is_uuid(&made.id) && made.email == "new@example.com" && names == ("Nia", "van Dam") && active
}

#[tokio::test]
async fn a_sign_up_from_outside_the_roles_list_makes_no_account() {
    for (role, ip, works) in [
        ("office", Some(OUTSIDE), false),
        ("office", None, false),
        ("office", Some(INSIDE), true),
        ("open", Some(OUTSIDE), true),
        ("", Some(OUTSIDE), true),
    ] {
        let (s, f) = with_ann("open").await;
        let cfg = ProviderConfig {
            signup_enabled: true,
            signup_role: role.into(),
            ..config()
        };
        let origin = crate::auth::Origin {
            ip: ip.map(String::from),
            ..from(INSIDE)
        };
        let answer = s.auth.account_for(&cfg, (&nia(), KEY), &origin).await;
        let answer = answer.map(|(made, link)| {
            assert!(!link, "the new account is linked already");
            made
        });
        let case = format!("{role} from {ip:?}: {answer:?}");
        assert_eq!(
            (answer.is_ok(), refused(&answer)),
            (works, !works),
            "{case}"
        );
        let people = f.users.users.lock().unwrap().len();
        assert_eq!(people, 1 + usize::from(works), "{case}");
        let linked = s
            .auth
            .providers
            .identities
            .owner("oidc", KEY)
            .await
            .unwrap();
        let made = answer.ok();
        assert_eq!(linked, made.as_ref().map(|u| u.id.clone()), "{case}");
        assert!(made.as_ref().is_none_or(is_nia), "{case}");
        let log = actions(&f.log);
        assert_eq!(log.is_empty(), !works, "{case}: {log:?}");
    }
}

/// Not in the test above: that one reads the account of `account_for`, and the use of an identity is recorded after it.
#[tokio::test]
async fn a_person_refused_for_their_address_is_not_linked_and_their_identity_is_not_used() {
    let (s, f) = with_ann("office").await;
    f.users.users.lock().unwrap()[0].email_verified = true;
    let method = s.auth.method("oidc").unwrap();
    let cfg = config();
    let sign_in = |ip| {
        let ann = Verified {
            email: Some("ann@example.com".into()),
            ..nia()
        };
        let person = (ann, KEY.to_string());
        s.auth
            .provider_sign_in(method, &cfg, person, false, from(ip))
    };
    let owner = || s.auth.providers.identities.owner("oidc", KEY);
    let used = || f.identities.used.lock().unwrap().clone();

    let first = sign_in(OUTSIDE).await;
    assert!(refused(&first), "{first:?}");
    assert_eq!(owner().await.unwrap(), None);
    assert_eq!(actions(&f.log), Vec::<String>::new());
    assert_eq!(f.outbox.queued(), []);
    assert_eq!(used(), Vec::<String>::new());

    let inside = sign_in(INSIDE).await;
    assert!(inside.is_ok(), "{inside:?}");
    assert_eq!(owner().await.unwrap().as_deref(), Some("u1"));
    assert_eq!(used(), [KEY]);

    let log = actions(&f.log);
    let linked = sign_in(OUTSIDE).await;
    assert!(refused(&linked), "{linked:?}");
    assert_eq!(used(), [KEY], "a refused sign-in is no use");
    assert_eq!(actions(&f.log), log);
}

/// Ann, of the role "office" and with a verified address, has two-factor sign-in on: her secret. The provider knows her as [`KEY`].
async fn ann_with_two_factor() -> (Services, Fakes, String) {
    let (s, f) = with_ann("office").await;
    f.users.users.lock().unwrap()[0].email_verified = true;
    let me = signed_in(&s, "ann@example.com", PASSWORD, from(INSIDE)).await;
    let (secret, _) = enrolled(&s, &me).await;
    (s, f, secret)
}

/// Ann comes back from the provider to the address `ip`.
async fn ann_signs_in(s: &Services, ip: &str) -> ApiResult<Finished> {
    let ann = Verified {
        email: Some("Ann@example.com".into()),
        ..nia()
    };
    let method = s.auth.method("oidc").unwrap();
    let person = (ann, KEY.to_string());
    s.auth
        .provider_sign_in(method, &config(), person, false, from(ip))
        .await
}

/// [`ann_signs_in`] with an answer that has to ask for the code: the ticket that waits for it.
async fn ticket_of_ann(s: &Services, ip: &str) -> String {
    match ann_signs_in(s, ip).await {
        Ok(Finished::Pending(ticket)) => ticket,
        other => panic!("no question for the code from {ip}: {other:?}"),
    }
}

/// What a provider sign-in leaves behind: the links in the activity, the messages about a sign-in method and the uses.
fn left_behind(f: &Fakes) -> (usize, usize, usize) {
    let links = actions(&f.log);
    let links = links.iter().filter(|a| a.starts_with("identity_linked"));
    let told = f.outbox.queued();
    let told = told.iter().filter(|m| m.1 == "sign_in_method_changed");
    let uses = f.identities.used.lock().unwrap().len();
    (links.count(), told.count(), uses)
}

/// Issue #1326. Not in the test above: Ann has no second factor there, so nothing is asked between the provider and the address.
#[tokio::test]
async fn before_the_code_the_answer_is_the_same_from_outside_and_nothing_is_linked_or_used() {
    let (s, f, secret) = ann_with_two_factor().await;
    // The first round would link by her address, the second signs in with the linked provider.
    for (before, after) in [((0, 0, 0), (1, 1, 1)), ((1, 1, 1), (1, 1, 2))] {
        for ip in [OUTSIDE, INSIDE] {
            let ticket = ticket_of_ann(&s, ip).await;
            assert_eq!(left_behind(&f), before, "asked from {ip}");
            forget_step(&f);
            let code = now_code(&secret);
            let answer = s.auth.finish_pending(&ticket, &code, from(ip)).await;
            assert_eq!(refused(&answer), ip == OUTSIDE, "{ip}: {answer:?}");
            assert_eq!(answer.is_ok(), ip == INSIDE, "{ip}: {answer:?}");
            let left = if ip == INSIDE { after } else { before };
            assert_eq!(left_behind(&f), left, "after the code from {ip}");
        }
    }
    let owner = s.auth.providers.identities.owner("oidc", KEY).await;
    assert_eq!(owner.unwrap().as_deref(), Some("u1"));
}

/// Issue #1326: the link waits for the code, so what it was decided on can change meanwhile. Not in the test above, where nothing does.
#[tokio::test]
async fn a_link_that_waits_for_the_code_is_made_only_while_it_still_fits() {
    // The address of the account changed or is no longer verified, or the account is not active (issue #1452), or it is an
    // administrator's by now (issue #1850): the ticket leads nowhere.
    for (email, verified, status, role) in [
        ("ann.new@example.com", true, "active", "office"),
        ("ann@example.com", false, "active", "office"),
        ("ann@example.com", true, "suspended", "office"),
        ("ann@example.com", true, "active", "root"),
    ] {
        let (s, f, secret) = ann_with_two_factor().await;
        let ticket = ticket_of_ann(&s, INSIDE).await;
        {
            let mut people = f.users.users.lock().unwrap();
            people[0].email = email.into();
            people[0].email_verified = verified;
            people[0].status = status.into();
            let mut roles = f.users.roles.lock().unwrap();
            roles.insert("u1".into(), vec![role.into()]);
        }
        forget_step(&f);
        let code = now_code(&secret);
        let answer = s.auth.finish_pending(&ticket, &code, from(INSIDE)).await;
        let gone = matches!(answer, Err(ApiError::InvalidToken));
        assert!(gone, "{email}, {verified}, {status}, {role}: {answer:?}");
        assert_eq!(
            left_behind(&f),
            (0, 0, 0),
            "{email}, {verified}, {status}, {role}"
        );
    }
    // The provider was linked from a profile meanwhile: by Ann herself it is only used, by another person it is refused.
    for (owner, works) in [("u1", true), ("u2", false)] {
        let (s, f, secret) = ann_with_two_factor().await;
        let ticket = ticket_of_ann(&s, INSIDE).await;
        let person = User {
            id: owner.into(),
            email: "linked@example.com".into(),
            ..User::default()
        };
        let (link, origin) = (("oidc", KEY, "ann@example.com"), from(INSIDE));
        let added = s.auth.add_identity(&person, link, "signup", &origin).await;
        added.unwrap();
        forget_step(&f);
        let code = now_code(&secret);
        let answer = s.auth.finish_pending(&ticket, &code, from(INSIDE)).await;
        let conflict = matches!(answer, Err(ApiError::Conflict(_)));
        assert_eq!((answer.is_ok(), conflict), (works, !works), "{answer:?}");
        assert_eq!(left_behind(&f), (1, 0, usize::from(works)), "{owner}");
    }
}

/// Issue #1452. Closest test: the one above, whose ticket still has its link to make. Here the provider is linked before the sign-in,
/// so the ticket stands on that link, which has to be there first and is then taken away.
#[tokio::test]
async fn a_sign_in_with_a_linked_provider_ends_only_while_the_link_and_the_account_stand() {
    for (change, works) in [
        ("nothing", true),
        ("unlinked", false),
        ("linked to another person", false),
        ("suspended", false),
    ] {
        let (s, f, secret) = ann_with_two_factor().await;
        let identities = &s.auth.providers.identities;
        let link = ("u1", "oidc", KEY);
        let audit = || Audit::new(&Caller::anon(), "test", "users", "u1");
        identities.add(link, "", audit()).await.unwrap();
        let ticket = ticket_of_ann(&s, INSIDE).await;
        if change == "suspended" {
            f.users.users.lock().unwrap()[0].status = change.into();
        } else if change != "nothing" {
            let linked = identities.of_user("u1").await.unwrap();
            assert!(identities
                .remove("u1", linked[0].id, audit())
                .await
                .unwrap());
        }
        if change == "linked to another person" {
            let other = ("u2", "oidc", KEY);
            identities.add(other, "", audit()).await.unwrap();
        }
        let before = actions(&f.log);
        forget_step(&f);
        let code = now_code(&secret);
        let answer = s.auth.finish_pending(&ticket, &code, from(INSIDE)).await;
        let gone = matches!(answer, Err(ApiError::InvalidToken));
        assert_eq!(
            (answer.is_ok(), gone),
            (works, !works),
            "{change}: {answer:?}"
        );
        assert_eq!(left_behind(&f), (0, 0, usize::from(works)), "{change}");
        assert_eq!(
            actions(&f.log) == before,
            !works,
            "{change}: a login is recorded"
        );
    }
}
