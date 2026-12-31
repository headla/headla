//! A save of a person writes only the fields its request changes (issue #1156): two saves of one person that both read the person
//! before either one writes keep the values of both, against PostgreSQL. A password is the exception (issue #1294): it is written only
//! while what it was checked against is still stored.
//!
//! The closest test is `a_change_is_saved_when_the_roles_stay_as_they_were` in `account_changes.rs`, which runs each write alone and only
//! asks whether something was stored; `two_role_changes_at_once_do_not_bring_a_role_back` in `access.rs` overlaps two lists of roles.
//! Neither looks at the other fields, nor runs a link or a password change of the person themselves.

use headla_core::{ApiError, ApiResult, Caller};
use headla_db::Purpose;
use headla_services::auth::verify_password;
use headla_services::{NewUser, Origin, UserPatch};
use headla_testkit::wait::overlapping;
use headla_testkit::{with_env, Env};

const OLD: &str = "a long passphrase 8841";
const NEW: &str = "another long passphrase 7702";
/// The password an administrator sets.
const SET: &str = "a passphrase of the administrator 3315";
const LINK: &str = "the secret of a link";

/// A person as they are stored: names, password, status, address and whether the address is verified.
type Person = (String, &'static str, String, String, bool);

/// Two saves at once, the status and the password (none for an account a provider made) the person starts with, and what is stored
/// after both: names, password, status, whether the address is the new one, and whether it is verified.
type Case = (
    [&'static str; 2],
    (&'static str, bool),
    (&'static str, &'static str, &'static str, bool, bool),
);

/// Saves that both count, whichever writes first.
const EITHER: [Case; 8] = [
    (
        ["name", "password"],
        ("active", true),
        ("New Name", SET, "active", false, false),
    ),
    (
        ["name", "suspension"],
        ("active", true),
        ("New Name", OLD, "suspended", false, false),
    ),
    (
        ["name", "own password"],
        ("active", true),
        ("New Name", NEW, "active", false, false),
    ),
    (
        ["suspension", "reset link"],
        ("active", true),
        ("Ann Old", NEW, "suspended", false, true),
    ),
    (
        ["suspension", "invite link"],
        ("invited", true),
        ("Ann Old", NEW, "suspended", false, true),
    ),
    (
        ["suspension", "address link"],
        ("active", true),
        ("Ann Old", OLD, "suspended", true, true),
    ),
    (
        ["password", "address link"],
        ("active", true),
        ("Ann Old", SET, "active", true, true),
    ),
    (
        ["suspension", "first password"],
        ("active", false),
        ("Ann Old", NEW, "suspended", false, false),
    ),
];

/// Saves whose result depends on the one that writes first, which is the first one named (issue #1294): a password checked against an
/// address or a password that is no longer stored is refused.
const IN_ORDER: [(Case, bool); 14] = [
    (moved(["address", "reset link"], OLD, false), true),
    // The link proves the address it went to, not the one an administrator writes after it.
    (moved(["reset link", "address"], NEW, false), false),
    // The proof of the new address is no proof for a link that went to the old one.
    (moved(["address link", "reset link"], OLD, true), true),
    (moved(["reset link", "address link"], NEW, true), false),
    (moved(["new account data", "reset link"], SET, false), true),
    (moved(["reset link", "new account data"], SET, false), false),
    (
        invited(["new account data", "invite link"], "invited"),
        true,
    ),
    (
        invited(["invite link", "new account data"], "active"),
        false,
    ),
    // The link was used before the administrator's password was written, and the account still has its address.
    (kept(["password", "reset link"], true, NEW, true), false),
    (kept(["reset link", "password"], true, SET, true), false),
    (kept(["password", "own password"], true, SET, false), true),
    (kept(["own password", "password"], true, SET, false), false),
    (
        kept(["password", "first password"], false, SET, false),
        true,
    ),
    (
        kept(["first password", "password"], false, SET, false),
        false,
    ),
];

/// Two saves of an active person that leave the new address, `verified` or not, and `password`.
const fn moved(saves: [&'static str; 2], password: &'static str, verified: bool) -> Case {
    let stored = ("Ann Old", password, "active", true, verified);
    (saves, ("active", true), stored)
}

/// Two saves of an invited person that leave the new address, the administrator's password and `status`.
const fn invited(saves: [&'static str; 2], status: &'static str) -> Case {
    let stored = ("Ann Old", SET, status, true, false);
    (saves, ("invited", true), stored)
}

/// Two saves of an active person, who starts with a password or without, that keep the address and leave `password`.
const fn kept(
    saves: [&'static str; 2],
    has_password: bool,
    password: &'static str,
    verified: bool,
) -> Case {
    let stored = ("Ann Old", password, "active", false, verified);
    (saves, ("active", has_password), stored)
}

/// The answer to the password change `what` when its password is not written: the one for a wrong current password, for an account that
/// has a password, or for a link that is not known.
fn refusal(what: &str) -> ApiError {
    match what {
        "own password" => ApiError::field("current_password", "That is not your current password."),
        "first password" => {
            ApiError::conflict("Your account has a password already: change it from your profile.")
        }
        _ => ApiError::invalid_token(),
    }
}

fn new_address(name: &str) -> String {
    format!("{name}.new@example.com")
}

/// Make the person `name`, signed in, and then with the status and the password the case starts with.
async fn person(env: &Env, name: &str, (status, password): (&str, bool)) -> Caller {
    let email = format!("{name}@example.com");
    let new = NewUser {
        email: email.clone(),
        password: OLD.into(),
        first_name: "Ann".into(),
        last_name: "Old".into(),
        roles: vec![],
    };
    let made = env.services.users.create(new, &Caller::system(None)).await;
    let id = made.expect("the person");
    let signed_in = env.caller(&email, OLD).await.expect("a session");
    let set = "UPDATE headla_users SET status = $2,
        password_hash = CASE WHEN $3 THEN password_hash ELSE '' END WHERE id = $1";
    let set = sqlx::query(set).bind(&id).bind(status).bind(password);
    set.execute(&env.db.pool).await.expect("the account");
    signed_in
}

/// A link (or ticket) of the person `id` for `purpose`; its secret.
async fn link(env: &Env, id: &str, purpose: Purpose, payload: &str) -> String {
    let secret = format!("{LINK} {id} {}", purpose.as_str());
    let digest: String = sqlx::query_scalar("SELECT encode(sha256(convert_to($1, 'UTF8')), 'hex')")
        .bind(&secret)
        .fetch_one(&env.db.pool)
        .await
        .expect("the digest");
    let stored = &env.repos.one_time;
    let issued = stored.issue_with((&digest, id, purpose), 600, payload);
    issued.await.expect("the link");
    secret
}

/// The link or ticket the save `what` of the person `id`, named `name`, uses; empty for a save without one. It is made before the two saves
/// start, as in life: made inside its save it could wait for the other save to end, and the link then went to an address the account
/// no longer had (issue #1205).
async fn link_for(env: &Env, what: &str, id: &str, name: &str) -> String {
    let address = format!("{name}@example.com");
    match what {
        "reset link" => link(env, id, Purpose::Reset, &address).await,
        "invite link" => link(env, id, Purpose::Invite, &address).await,
        "address link" => link(env, id, Purpose::EmailChange, &new_address(name)).await,
        "first password" => link(env, id, Purpose::Fresh, "").await,
        _ => String::new(),
    }
}

/// Make the save `what` of the person `who`, named `name`, with its link `secret`.
async fn save(env: &Env, what: &str, who: &Caller, name: &str, secret: &str) -> ApiResult<()> {
    let id = who.user.as_deref().unwrap_or_default();
    let auth = &env.services.auth;
    let from = Origin::default;
    let mut patch = UserPatch::default();
    match what {
        "name" => {
            patch.first_name = Some("New".into());
            patch.last_name = Some("Name".into());
        }
        "password" => patch.password = Some(SET.into()),
        "suspension" => patch.status = Some("suspended".into()),
        "address" => patch.email = Some(new_address(name)),
        "new account data" => {
            patch.email = Some(new_address(name));
            patch.password = Some(SET.into());
        }
        "own password" => return auth.change_password(who, OLD, NEW).await.map(|_| ()),
        "reset link" | "invite link" => return auth.set_password(secret, NEW, from()).await,
        "address link" => {
            let confirmed = env.services.account.confirm_email_change(secret, from());
            return confirmed.await.map(|_| ());
        }
        "first password" => return auth.add_password(who, secret, NEW).await,
        other => panic!("no such save: {other}"),
    }
    let users = &env.services.users;
    let saved = users.update(id, &patch, &Caller::system(None)).await;
    saved.map(|_| ())
}

/// The person `id` as they are stored.
async fn stored(env: &Env, id: &str) -> Person {
    let u = env.repos.users.get(id).await.expect("a read");
    let u = u.expect("the person");
    let names = format!("{} {}", u.first_name, u.last_name);
    let mut password = "another one";
    for known in [OLD, NEW, SET] {
        if verify_password(known, &u.password_hash).await == Ok(true) {
            password = known;
        }
    }
    (names, password, u.status, u.email, u.email_verified)
}

/// Make the two saves of `case` at once, the first one named writing first, for a new person named `name`; the second one is refused when
/// `refused`.
async fn check(env: &Env, name: &str, ([a, b], start, expected): Case, refused: bool) {
    let who = person(env, name, start).await;
    let id = who.user.clone().unwrap_or_default();
    let links = [
        link_for(env, a, &id, name).await,
        link_for(env, b, &id, name).await,
    ];
    let one = save(env, a, &who, name, &links[0]);
    let two = save(env, b, &who, name, &links[1]);
    let answers = overlapping(&env.db.pool, &[&id], one, two).await;
    let second = if refused { Err(refusal(b)) } else { Ok(()) };
    assert_eq!(answers, (Ok(()), second), "{a}, then {b}");
    let (names, password, status, moved, verified) = expected;
    let email = match moved {
        true => new_address(name),
        false => format!("{name}@example.com"),
    };
    let expected = (names.into(), password, status.into(), email, verified);
    assert_eq!(stored(env, &id).await, expected, "{a}, then {b}");
}

#[tokio::test]
async fn two_saves_of_a_person_at_once_keep_the_values_of_both() {
    with_env(true, |env| async move {
        for (i, ([a, b], start, expected)) in EITHER.into_iter().enumerate() {
            for (order, saves) in [[a, b], [b, a]].into_iter().enumerate() {
                let name = format!("person-{i}-{order}");
                check(&env, &name, (saves, start, expected), false).await;
            }
        }
        for (i, (case, refused)) in IN_ORDER.into_iter().enumerate() {
            check(&env, &format!("ordered-{i}"), case, refused).await;
        }
    })
    .await;
}
