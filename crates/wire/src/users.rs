//! The shapes of `/users`: a person, the signed-in person with what the admin needs to know about them, and the bodies that make
//! and change them.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One person, as `GET /users`, `GET /users/{id}`, and the writes of `/users` show them. A field is left out when the caller may not read
/// it (a grant to read people can be limited to some fields, issue #1142); the id is always there.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct User {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub first_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub last_name: Option<String>,
    /// The ids of the roles they hold.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub roles: Option<Vec<String>>,
    /// `active`, `invited`, `suspended` or `archived`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub status: Option<String>,
    /// When they last signed in (null: never).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_access: Option<Option<String>>,
    /// The time zone the person chose (issue #109); none: the project's default, else their browser's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_zone: Option<String>,
    /// When the account lock ends, while the account is locked (issue #283); none when it is not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_until: Option<String>,
}

/// Which admin areas the signed-in person may manage.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CanManage {
    pub schema: bool,
    pub users: bool,
    pub roles: bool,
    pub activity: bool,
    pub settings: bool,
    pub tokens: bool,
    pub jobs: bool,
    pub webhooks: bool,
}

impl CanManage {
    /// Whether the area named (`schema`, `users`, `roles`, `activity`, `settings`, `tokens`, `jobs`, `webhooks`) is theirs to manage; a name
    /// that is no area is not.
    pub fn allows(&self, area: &str) -> bool {
        match area {
            "schema" => self.schema,
            "users" => self.users,
            "roles" => self.roles,
            "activity" => self.activity,
            "settings" => self.settings,
            "tokens" => self.tokens,
            "jobs" => self.jobs,
            "webhooks" => self.webhooks,
            _ => false,
        }
    }
}

impl User {
    /// Their first and last name; None when they have none or it may not be read.
    pub fn full_name(&self) -> Option<String> {
        let part = |name: &Option<String>| name.as_deref().unwrap_or_default().trim().to_string();
        let full = format!("{} {}", part(&self.first_name), part(&self.last_name));
        Some(full.trim().to_string()).filter(|name| !name.is_empty())
    }

    /// What they are called: their name, else their email address; None when neither can be read.
    pub fn name(&self) -> Option<String> {
        self.full_name()
            .or_else(|| Some(self.address().to_string()).filter(|email| !email.is_empty()))
    }

    /// Their email address; "" when it may not be read.
    pub fn address(&self) -> &str {
        self.email.as_deref().unwrap_or_default()
    }

    /// The ids of the roles they hold; none when they may not be read.
    pub fn held(&self) -> &[String] {
        self.roles.as_deref().unwrap_or_default()
    }

    /// Their status; "" when it may not be read.
    pub fn state(&self) -> &str {
        self.status.as_deref().unwrap_or_default()
    }

    /// When they last signed in; None when they never did or it may not be read.
    pub fn last_sign_in(&self) -> Option<&str> {
        self.last_access.as_ref()?.as_deref()
    }
}

/// The email of the person with this id, when they are in the list and it may be read.
pub fn email_of<'a>(users: &'a [User], id: &str) -> Option<&'a str> {
    users.iter().find(|u| u.id == id)?.email.as_deref()
}

/// The email of the person with this id, else their name; None when they are not in the list or neither may be read.
pub fn email_or_name(users: &[User], id: &str) -> Option<String> {
    email_of(users, id)
        .map(String::from)
        .or_else(|| users.iter().find(|u| u.id == id)?.name())
}

/// The theme the person chose: `system`, `light`, `dark` or `custom`, and the custom theme they made (a document `headla-core`
/// reads and checks; null when there is none).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Preferences {
    pub theme: String,
    pub custom_theme: Value,
    /// The language they chose for the admin (a language tag); left out when they chose none (the language of the browser).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// The time zone they chose (issue #109); left out when they chose none (the project's default, else the browser's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_zone: Option<String>,
    /// The size of the text: `small`, `default`, `large` or `larger`.
    pub text_size: String,
    /// The font of the text: `default` or `atkinson`.
    pub font: String,
}

impl Default for Preferences {
    fn default() -> Preferences {
        Preferences {
            theme: "system".into(),
            custom_theme: Value::Null,
            language: None,
            text_size: "default".into(),
            font: "default".into(),
            time_zone: None,
        }
    }
}

/// The signed-in person, as `GET /users/me` shows them: the person and what the admin should show them.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Me {
    #[serde(flatten)]
    pub user: User,
    pub superuser: bool,
    /// Whether email can be sent now (so the admin offers invites).
    pub mail_ready: bool,
    /// Two-factor sign-in is on for them.
    pub two_factor: bool,
    /// A role of theirs requires two-factor sign-in.
    pub two_factor_required: bool,
    /// It is required and not set up yet: only the setup is allowed until it is.
    pub two_factor_setup_required: bool,
    /// They may open a browser session of the admin ("May use the admin" of their roles); it does not limit the API.
    pub admin_access: bool,
    /// The shortest password they may choose now.
    pub password_min_length: u32,
    pub can_manage: CanManage,
    pub preferences: Preferences,
}

/// `POST /users`: a new person with a password, or (the same shape without one) what an invite needs.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewUser {
    #[serde(default)]
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    #[serde(default)]
    pub roles: Vec<String>,
}

/// `PATCH /users/{id}`: what changes; what is left out stays.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UserChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

/// `PATCH /users/me/preferences`: the choice, and the custom theme when it changes (`Some(null)` removes it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreferencesChange {
    pub theme: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_theme: Option<Value>,
}

/// `PATCH /users/me/preferences` with only the reading choice: the size of the text and the font (what is left out stays).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadingChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
}

/// `PATCH /users/me/preferences` with only a language: a tag, or none to follow the browser (`null`); a zone goes as `time_zone`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LanguageChange {
    pub language: Option<String>,
}

crate::json_read!(User {
    id,
    email: default,
    first_name: default,
    last_name: default,
    roles: default,
    status: default,
    last_access: nullable,
    time_zone: default,
    locked_until: default
});

crate::json_read!(CanManage {
    schema: default,
    users: default,
    roles: default,
    activity: default,
    settings: default,
    tokens: default,
    webhooks: default,
    jobs: default
});

crate::json_read!(Preferences {
    theme,
    custom_theme: default,
    language: default,
    text_size: default,
    font: default,
    time_zone: default
});

crate::json_read!(Me {
    user: flatten,
    superuser: default,
    mail_ready: default,
    two_factor: default,
    two_factor_required: default,
    two_factor_setup_required: default,
    admin_access: default,
    password_min_length: default,
    can_manage: default,
    preferences: default
});
#[cfg(test)]
#[path = "users_tests.rs"]
mod tests;
