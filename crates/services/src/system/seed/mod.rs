//! Demo content for a fresh project: roles, three logins, collections, items,
//! grants and row policies.

mod access;
mod collections;
mod content;

use crate::shared::saved::save_permissions;
use crate::users::NewUser;
use crate::Services;
use headla_core::*;

/// The ids the demo grants and policies name the demo roles by (the built-in ones are fixed).
pub(super) struct DemoRoles {
    pub editor: String,
    pub author: String,
}

/// Make the demo roles, each with a fixed id and its word as its key: the built-in Administrator role through the
/// setup (the one place that makes a superuser), then Editor and Author. `anon` and `authenticated` come from the
/// initial migration.
async fn roles(s: &Services, sys: &Caller) -> ApiResult<DemoRoles> {
    s.setup
        .administrator_role(demo::ADMINISTRATOR_ROLE_ID, sys)
        .await?;
    let mut ids = vec![];
    for (key, id, name, description) in [
        (
            "editor",
            demo::EDITOR_ROLE_ID,
            "Editor",
            "Writes and publishes all content",
        ),
        (
            "author",
            demo::AUTHOR_ROLE_ID,
            "Author",
            "Writes their own articles",
        ),
    ] {
        let role = Role {
            id: id.into(),
            key: Some(key.into()),
            name: name.into(),
            description: description.into(),
            is_superuser: false,
            require_two_factor: false,
            admin_access: true,
            based_on: None,
            ip_allow: vec![],
        };
        s.roles.insert(&role, sys).await?;
        ids.push((key, role.id));
    }
    let id_of = |key: &str| {
        ids.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, id)| id.clone())
    };
    Ok(DemoRoles {
        editor: id_of("editor").unwrap_or_default(),
        author: id_of("author").unwrap_or_default(),
    })
}

async fn user(
    s: &Services,
    sys: &Caller,
    email: &str,
    password: &str,
    name: (&str, &str),
    role: &str,
) -> ApiResult<String> {
    let new = NewUser {
        email: email.into(),
        password: password.into(),
        first_name: name.0.into(),
        last_name: name.1.into(),
        roles: vec![role.into()],
    };
    s.users.create_demo(new, sys).await
}

/// Add the demo content. `saved` is called once, after the first account, the administrator: from then on the project counts as set
/// up and is never seeded again, whatever fails later (issue #1690).
pub(crate) async fn run(
    s: &Services,
    passwords: &DemoPasswords,
    saved: &(dyn Fn() + Sync),
) -> ApiResult<()> {
    let sys = Caller::system(None);
    let demo_roles = roles(s, &sys).await?;
    // People first: authors link to the user who writes as them.
    let mut ids = vec![];
    for (account, password) in demo::ACCOUNTS.iter().zip(&passwords.0) {
        let name = (account.first_name, account.last_name);
        ids.push(user(s, &sys, account.email, password, name, account.role).await?);
        if ids.len() == 1 {
            saved();
        }
    }
    let (admin, author) = (ids[0].clone(), ids[2].clone());
    // The collection of uploaded files comes first: the demo editors and authors are given grants on it, and the articles link to it.
    s.files.ensure().await?;
    collections::create(s, &sys).await?;
    content::create(s, &sys, &author, &admin).await?;
    // The seeding starts the log fresh. It keeps the entry that made each demo role, so the page of a role names when it was made
    // (issue #423), and the entry of the demo content last.
    let by = Caller::system(Some(admin));
    let made = [
        demo::ADMINISTRATOR_ROLE_ID,
        demo::EDITOR_ROLE_ID,
        demo::AUTHOR_ROLE_ID,
    ];
    let mut log: Vec<Audit> = made
        .iter()
        .map(|id| Audit::new(&by, "create", "roles", *id))
        .collect();
    log.push(Audit::new(&by, "create", "project", "demo content"));
    let order = ["articles", "authors", "site_settings", "files"];
    let settings = s.repos.settings.clone();
    save_permissions(&s.ctx, async move {
        let grants = access::grants(&demo_roles);
        let rules = access::row_policies(&demo_roles);
        settings.finish_seed(&grants, &rules, &order, &log).await
    })
    .await
}
