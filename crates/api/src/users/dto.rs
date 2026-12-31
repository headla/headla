//! User DTOs: the user as the API shows it, and parsing new users and changes.

use headla_core::users::personal::Personal;
use headla_core::users::reading::Reading;
use headla_core::users::theme::Preferences;
use headla_services::{Me, NewUser, UserPatch, UserWithRoles};
use headla_wire::users as wire;
use serde_json::Value;

/// The user as `/users` returns it: the wire shape of `headla-wire`, without the fields the caller may not read (issue #1142).
pub fn user_wire(u: &UserWithRoles) -> wire::User {
    let user = &u.user;
    let text = |field: &str, value: &String| u.shows(field).then(|| value.clone());
    wire::User {
        id: user.id.clone(),
        email: text("email", &user.email),
        first_name: text("first_name", &user.first_name),
        last_name: text("last_name", &user.last_name),
        roles: u.shows("roles").then(|| u.roles.clone()),
        status: text("status", &user.status),
        last_access: u.shows("last_access").then(|| user.last_access.clone()),
        time_zone: user.time_zone.clone(),
        locked_until: u
            .locked_until
            .map(|secs| headla_core::time::iso_of(secs).replace("+00:00", "Z")),
    }
}

pub fn user_json(u: &UserWithRoles) -> Value {
    serde_json::to_value(user_wire(u)).unwrap_or(Value::Null)
}

/// The signed-in person as `GET /users/me` shows them.
pub fn me_wire(me: &Me) -> wire::Me {
    let can = |area: &str| {
        me.can_manage
            .iter()
            .any(|(a, allowed)| *a == area && *allowed)
    };
    wire::Me {
        user: user_wire(&me.user),
        superuser: me.superuser,
        mail_ready: me.mail_ready,
        two_factor: me.two_factor,
        two_factor_required: me.two_factor_required,
        two_factor_setup_required: me.two_factor_setup_required,
        admin_access: me.admin_access,
        password_min_length: u32::try_from(me.password_min_length).unwrap_or(u32::MAX),
        can_manage: wire::CanManage {
            schema: can("schema"),
            users: can("users"),
            roles: can("roles"),
            activity: can("activity"),
            settings: can("settings"),
            tokens: can("tokens"),
            jobs: can("jobs"),
            webhooks: can("webhooks"),
        },
        preferences: preferences_wire(
            &me.preferences,
            &Personal {
                language: me.language.clone(),
                time_zone: me.time_zone.clone(),
            },
            &me.reading,
        ),
    }
}

/// The signed-in person as JSON.
pub fn me_json(me: &Me) -> Value {
    serde_json::to_value(me_wire(me)).unwrap_or(Value::Null)
}

/// The preferences as the API shows them: the theme, the language and the time zone the person chose, and the size and font of the text.
pub fn preferences_wire(
    p: &Preferences,
    personal: &Personal,
    reading: &Reading,
) -> wire::Preferences {
    wire::Preferences {
        theme: p.choice.id().to_string(),
        custom_theme: p.custom_json(),
        language: personal.language.clone(),
        time_zone: personal.time_zone.clone(),
        text_size: reading.text_size.clone(),
        font: reading.font.clone(),
    }
}

/// `POST /users`: the `NewUser` of `headla-wire` (a password left out is empty, and the service answers for it).
pub use headla_wire::users::NewUser as NewUserBody;

/// What the service creates from the body of `POST /users`.
pub fn new_user(b: NewUserBody) -> NewUser {
    NewUser {
        email: b.email,
        password: b.password.unwrap_or_default(),
        first_name: b.first_name,
        last_name: b.last_name,
        roles: b.roles,
    }
}

/// `PATCH /users/{id}`: the `UserChange` of `headla-wire`. A member of the wrong type is refused when the body is read.
pub fn user_patch(c: headla_wire::users::UserChange) -> UserPatch {
    UserPatch {
        first_name: c.first_name,
        last_name: c.last_name,
        email: c.email,
        password: c.password,
        roles: c.roles,
        status: c.status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Closest test: `patches_ignore_wrong_types`, which sends wrong types; this sends the body the admin writes (`UserChange`),
    // which is what `PATCH /users/{id}` must keep accepting (issue #233).
    #[test]
    fn a_body_the_admin_writes_is_read_member_by_member() {
        let change = headla_wire::users::UserChange {
            email: Some("a@b.co".into()),
            first_name: Some("Ada".into()),
            roles: Some(vec!["editor".into()]),
            status: Some("active".into()),
            ..headla_wire::users::UserChange::default()
        };
        let p = user_patch(change);
        assert_eq!(
            (
                p.email.as_deref(),
                p.first_name.as_deref(),
                p.roles,
                p.status.as_deref(),
                p.password
            ),
            (
                Some("a@b.co"),
                Some("Ada"),
                Some(vec!["editor".to_string()]),
                Some("active"),
                None
            )
        );
    }

    #[test]
    fn a_member_of_the_wrong_type_is_refused_when_the_body_is_read() {
        let wrong = json!({"first_name": 5, "roles": ["a", 1]});
        assert!(serde_json::from_value::<headla_wire::users::UserChange>(wrong).is_err());
        let p = user_patch(
            serde_json::from_value(json!({"first_name": "Ada", "roles": ["a"]})).unwrap(),
        );
        assert_eq!(
            (p.first_name.as_deref(), p.roles),
            (Some("Ada"), Some(vec!["a".to_string()]))
        );
    }

    #[test]
    fn a_new_user_without_a_password_has_an_empty_one() {
        let b: NewUserBody = serde_json::from_value(json!({"email": "a@b.co"})).unwrap();
        assert_eq!((new_user(b).password.as_str(), true), ("", true));
    }

    // Closest test: `a_body_the_admin_writes_is_read_member_by_member`, which reads a change into the service's shape; this writes
    // the preferences out, the other way, so it has no body to extend (issue #109: the language and time zone a person chose).
    #[test]
    fn the_preferences_show_the_theme_language_and_time_zone_chosen() {
        let prefs = Preferences {
            choice: headla_core::users::theme::Choice::Dark,
            custom: None,
        };
        let personal = Personal {
            language: Some("ar".into()),
            time_zone: Some("Asia/Yangon".into()),
        };
        let reading = Reading {
            text_size: "large".into(),
            font: "atkinson".into(),
        };
        let w = preferences_wire(&prefs, &personal, &reading);
        assert_eq!(
            (
                w.theme.as_str(),
                w.language.as_deref(),
                w.time_zone.as_deref()
            ),
            ("dark", Some("ar"), Some("Asia/Yangon"))
        );
        assert_eq!(
            (w.text_size.as_str(), w.font.as_str()),
            ("large", "atkinson")
        );
    }
}
