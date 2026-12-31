//! A save of the project settings writes only the settings its request changes (issue #1889): two saves that overlap keep the values of
//! both, against PostgreSQL, and what only an administrator changes is decided on what is stored when the save writes.
//!
//! The closest test is `settings_save_and_load_through_one_row` in `settings.rs`, which makes one save alone; that file is at the 300-line
//! limit. `person_saves.rs` overlaps two saves of a person, whose row and whose services these saves never touch.

use headla_core::{ActivityQuery, ApiError, ApiResult, Caller, Settings, SettingsPatch};
use headla_services::NewUser;
use headla_testkit::wait::{wait_for_lock_waiters, WORKER};
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::{json, Value};

const PASSWORD: &str = "an office manager 7741";

/// Someone who may change every setting that needs no administrator.
async fn office(env: &Env) -> Caller {
    let (s, sys) = (&env.services, Caller::system(None));
    let role = s.roles.create("Office", "", &sys).await.expect("the role");
    let right = ("headla:settings", "update");
    let grant = s
        .roles
        .set_grant(&role, right.0, right.1, Some("allow"), None, &sys);
    grant.await.expect("the grant");
    let person = NewUser {
        email: "office@example.com".into(),
        password: PASSWORD.into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: vec![role],
    };
    s.users.create(person, &sys).await.expect("the person");
    let signed_in = env.caller("office@example.com", PASSWORD).await;
    signed_in.expect("the person signs in")
}

async fn save(env: &Env, body: &Value, who: &Caller) -> ApiResult<Settings> {
    let patch = SettingsPatch::from_json(body)?;
    let saved = env.services.settings.update(&patch, who).await;
    saved.map(|(settings, _)| settings)
}

/// Make the saves `first` and `second` at once: the row is held until both wait for it, so each has made every read it makes without a
/// lock before the other one writes. `first` waits first, so it writes first.
async fn overlapping(
    env: &Env,
    first: (&Value, &Caller),
    second: (&Value, &Caller),
) -> [ApiResult<Settings>; 2] {
    let mut held = env.db.pool.begin().await.expect("a transaction");
    sqlx::query("SELECT id FROM headla_settings WHERE id = 1 FOR UPDATE")
        .execute(&mut *held)
        .await
        .expect("the row");
    let first_waits = tokio::sync::Notify::new();
    let release = async {
        wait_for_lock_waiters(&mut held, 1, WORKER).await;
        first_waits.notify_one();
        wait_for_lock_waiters(&mut held, 2, WORKER).await;
        held.commit().await.expect("the row is free");
    };
    let later = async {
        first_waits.notified().await;
        save(env, second.0, second.1).await
    };
    let (a, b, ()) = tokio::join!(save(env, first.0, first.1), later, release);
    [a, b]
}

/// The names of the settings each entry of the activity list gives, before and after, oldest first.
async fn logged(env: &Env, admin: &Caller) -> Vec<[Vec<String>; 2]> {
    let all = ActivityQuery {
        limit: -1,
        sort: vec!["id".into()],
        ..Default::default()
    };
    let names = |v: Option<Value>| -> Vec<String> {
        let map = v.and_then(|v| v.as_object().cloned()).unwrap_or_default();
        let mut names: Vec<String> = map.keys().cloned().collect();
        names.sort();
        names
    };
    let list = env.services.activity.list(&all, admin).await;
    let list = list.expect("the activity list").into_iter();
    list.filter(|a| a.collection == "settings")
        .map(|a| [names(a.before), names(a.after)])
        .collect()
}

#[tokio::test]
async fn two_overlapping_saves_keep_the_settings_of_both_and_log_their_own() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let office = office(&env).await;
        for (i, server_first) in [true, false].into_iter().enumerate() {
            let security = ["tls", "none"][i];
            let server = json!({
                "smtp_host": format!("mail{i}.example.com"), "smtp_port": 2525 + i, "smtp_security": security,
                "smtp_username": format!("mailer{i}"), "smtp_password": format!("secret {i}"),
                "mail_from": format!("team{i}@example.com"),
            });
            let name = json!({"project_name": format!("Shop {i}"), "password_min_length": 20 + i});
            let (server, name) = ((&server, &admin), (&name, &office));
            let before = logged(&env, &admin).await.len();
            let mail = if server_first {
                let [server, name] = overlapping(&env, server, name).await;
                name.expect("the name is saved");
                server.expect("the mail server is saved").mail
            } else {
                let [name, server] = overlapping(&env, name, server).await;
                name.expect("the name is saved");
                server.expect("the mail server is saved").mail
            };
            let (now, _) = env.services.settings.get(&admin).await.unwrap();
            assert_eq!(now.mail, mail, "server first: {server_first}");
            assert_eq!(now.mail.host, format!("mail{i}.example.com"));
            assert!(now.mail.password_enc == mail.password_enc && mail.password_enc.is_some());
            assert_eq!(now.project_name, format!("Shop {i}"));
            assert_eq!(now.password_min_length, 20 + i as u32);
            let mut own = [
                vec!["mail_from", "smtp_host", "smtp_password", "smtp_port", "smtp_security", "smtp_username"],
                vec!["password_min_length", "project_name"],
            ];
            // The first password is one more setting that changes: there was none.
            if i == 0 {
                own[0].insert(3, "smtp_password_set");
            }
            if !server_first {
                own.reverse();
            }
            let entries = &logged(&env, &admin).await[before..];
            let want: Vec<_> = own.iter().map(|names| [names.clone(), names.clone()]).collect();
            assert_eq!(entries, want, "server first: {server_first}");
        }
    })
    .await;
}

#[tokio::test]
async fn an_old_mail_server_sent_as_it_was_is_refused_once_another_one_is_stored() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let office = office(&env).await;
        let server = json!({"smtp_host": "mail.example.com"});
        let old = json!({"smtp_host": "", "project_name": "Shop"});
        let [saved, refused] = overlapping(&env, (&server, &admin), (&old, &office)).await;
        saved.expect("the mail server is saved");
        let why = "Only an administrator can change the setting \"smtp_host\".";
        assert_eq!(refused.err(), Some(ApiError::ForbiddenBecause(why.into())));
        let (now, _) = env.services.settings.get(&admin).await.unwrap();
        let stored = (now.mail.host.as_str(), now.project_name.as_str());
        assert_eq!(stored, ("mail.example.com", "Headla Demo"));
        assert_eq!(
            logged(&env, &admin).await.len(),
            1,
            "the refused save is not logged"
        );
    })
    .await;
}
