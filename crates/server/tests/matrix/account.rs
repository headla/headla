//! The account a request under `/auth` or `/users/me` is about: its password, its session, the links and tickets sent to it, its codes and
//! its linked provider. Its names are the `<name>`s of `access_matrix.table`.

use super::Cell;
use crate::common::providers::{begin, FLOW};
use crate::common::{next_code, send, turn_on};
use headla_services::auth::twofactor::current_code;
use headla_testkit::provider_server::Person;
use serde_json::Value;

/// The part called `name` of the account, or None when it has no such part.
pub async fn make(cell: &mut Cell<'_>, name: &str) -> Option<String> {
    let me = cell.me.clone();
    let moved = format!("confirmed-{}@example.com", cell.n);
    Some(match name {
        "email" => me.email,
        "password" => me.password,
        "new-password" => "fixture-key-echo-2094-unused".into(),
        "refresh" => me.refresh,
        "own-session" => {
            let sql = "SELECT s.id FROM headla_sessions s JOIN headla_users u ON u.id = s.user_id WHERE u.email = $1";
            cell.kit.read(sql, &me.email).await
        }
        "reset" => ticket(cell, "reset", &me.email).await,
        "confirm" => ticket(cell, "email_change", &moved).await,
        "ticket" => {
            // An account a provider made: it has a linked sign-in and no password.
            identity(cell).await;
            let sql = "UPDATE headla_users SET password_hash = '' WHERE email = $1 AND password_hash <> $2";
            cell.kit.run(sql, &me.email, "").await;
            ticket(cell, "fresh", "google").await
        }
        "pending" => {
            two_factor(cell).await;
            // The method, and whether the browser stays signed in.
            ticket(cell, "pending", "google|1").await
        }
        "totp" => {
            let secret = two_factor(cell).await;
            next_code(cell.kit.env, &secret).await
        }
        "setup-code" => set_up_code(cell).await,
        "identity" => identity(cell).await,
        "linked" => {
            identity(cell).await;
            "google".into()
        }
        "flow" => flow(cell).await,
        _ => return None,
    })
}

/// A good link or ticket of the account, as the server stores one: only the digest of its secret, and what it applies.
async fn ticket(cell: &Cell<'_>, purpose: &str, payload: &str) -> String {
    let secret = format!("matrix-{purpose}-{}", cell.n);
    let sql = "INSERT INTO headla_one_time_tokens (token_hash, user_id, purpose, payload, expires)
         SELECT encode(sha256(convert_to($1, 'UTF8')), 'hex'), id, $2, $3, now() + interval '5 minutes'
         FROM headla_users WHERE email = $4";
    let row = sqlx::query(sql).bind(&secret).bind(purpose).bind(payload);
    let done = row.bind(&cell.me.email).execute(&cell.kit.env.db.pool);
    assert_eq!(done.await.unwrap().rows_affected(), 1, "{purpose}");
    secret
}

/// The provider account linked to the account; the id of the link.
async fn identity(cell: &Cell<'_>) -> String {
    let sql = "INSERT INTO headla_identities (user_id, provider, subject)
         SELECT id, 'google', $2 FROM headla_users WHERE email = $1";
    // The key of a link: the provider's address and the subject there.
    let subject = format!("{}|matrix-{}", cell.kit.rig.idp.base(), cell.n);
    let email = &cell.me.email;
    cell.kit.run(sql, email, &subject).await;
    let sql = "SELECT id::text FROM headla_identities WHERE subject = $1";
    cell.kit.read(sql, &subject).await
}

/// Two-factor sign-in is on for the account (turned on once for a request); its secret.
async fn two_factor(cell: &mut Cell<'_>) -> String {
    if let Some(secret) = cell.made.get("secret") {
        return secret.clone();
    }
    let (secret, _) = turn_on(&cell.kit.s, &mut cell.me.access).await;
    cell.made.insert("secret".into(), secret.clone());
    secret
}

/// The code that confirms a two-factor setup the account has begun.
async fn set_up_code(cell: &Cell<'_>) -> String {
    let access = Some(cell.me.access.as_str());
    let begun = send(&cell.kit.s, "POST", "/auth/2fa/setup", access, Value::Null).await;
    let secret = begun.body["data"]["secret"].as_str().unwrap_or_default();
    current_code(secret).await.unwrap_or_default()
}

/// The account's browser comes back from the provider that agreed to the sign-in: the query it brings, and its cookie.
async fn flow(cell: &mut Cell<'_>) -> String {
    identity(cell).await;
    let rig = &cell.kit.rig;
    let person = Person::new(&format!("matrix-{}", cell.n), &cell.me.email);
    rig.idp.sign_in_as(person);
    let begun = begin(rig, "google").await;
    let back = rig.idp.approve(&begun.authorize).unwrap();
    cell.cookie = format!("{FLOW}={}", begun.binding);
    back.split_once('?').unwrap_or_default().1.to_string()
}
