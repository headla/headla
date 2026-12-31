//! Decisions: may this caller use a privilege on a collection or system resource?

use crate::enforcer::{role_subject, user_subject, Access};
use crate::rules::limiting_roles;
use casbin::CoreApi;
use headla_core::*;

impl Access {
    fn enforce(&self, sub: String, obj: &str, act: &str) -> bool {
        self.enforcer.enforce((sub, obj, act)).unwrap_or(false)
    }

    /// May this caller use `privilege` on `obj` (a collection or system resource)?
    pub fn can(&self, caller: &Caller, obj: &str, privilege: &str) -> bool {
        if caller.superuser {
            return true;
        }
        match &caller.user {
            // Users without explicit roles still count as `authenticated`.
            Some(u) if self.snap.user_roles.iter().any(|ur| &ur.user_id == u) => {
                self.enforce(user_subject(u), obj, privilege)
            }
            Some(_) => self.enforce(role_subject(AUTHENTICATED_ROLE), obj, privilege),
            // An API token has no user: only its one role counts, with the roles that one is based on.
            None => match (&caller.token, caller.roles.as_slice()) {
                (Some(_), [role]) => self.enforce(role_subject(role), obj, privilege),
                _ => self.enforce(role_subject(ANON_ROLE), obj, privilege),
            },
        }
    }

    /// Same as `can`, as an error.
    pub fn require(&self, caller: &Caller, obj: &str, privilege: &str) -> ApiResult<()> {
        if self.can(caller, obj, privilege) {
            Ok(())
        } else {
            Err(ApiError::forbidden())
        }
    }

    /// Does any of these roles have superuser rights?
    pub fn any_superuser(&self, roles: &[String]) -> bool {
        roles
            .iter()
            .any(|r| self.snap.role(r).map(|x| x.is_superuser).unwrap_or(false))
    }

    /// Does any of these roles (ids or keys), or a role one of them is based on (issue #1197), require two-factor sign-in?
    pub fn requires_two_factor(&self, roles: &[String]) -> bool {
        limiting_roles(&self.snap, roles).any(|r| r.require_two_factor)
    }

    /// The caller for a signed-in user: their roles plus `authenticated`, and the roles these are based on in `held`.
    pub fn caller_for(&self, user_id: &str) -> Caller {
        let mut roles = self.snap.roles_of(user_id);
        roles.push(AUTHENTICATED_ROLE.into());
        roles.sort();
        roles.dedup();
        Caller {
            user: Some(user_id.into()),
            superuser: self.any_superuser(&roles),
            held: self.snap.held(&roles),
            roles,
            ip: None,
            request: None,
            token: None,
            session: None,
            two_factor_pending: false,
            agent: None,
            token_person: None,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn grant(role: &str, coll: &str, privilege: &str, effect: &str) -> Grant {
        Grant::whole(role, coll, privilege, effect)
    }

    pub(crate) fn role(id: &str, superuser: bool) -> Role {
        Role {
            id: id.into(),
            key: None,
            name: id.into(),
            description: String::new(),
            is_superuser: superuser,
            // The public role and the administrators require two-factor sign-in, the editors do not (issue #576).
            require_two_factor: id == ANON_ROLE || id == "admin",
            admin_access: true,
            based_on: None,
            ip_allow: vec![],
        }
    }

    pub(crate) fn member(user: &str, role: &str) -> UserRole {
        UserRole {
            user_id: user.into(),
            role_id: role.into(),
        }
    }

    async fn engine() -> Option<Access> {
        let snap = Snapshot {
            roles: vec![
                role(ANON_ROLE, false),
                role("admin", true),
                role("editor", false),
                role("no_deletes", false),
                role("no_reads", false),
            ],
            grants: vec![
                grant(ANON_ROLE, "articles", "select", "allow"),
                // Issue #744: only the public read grants are shared with every caller, not this one.
                grant(ANON_ROLE, "articles", "insert", "allow"),
                // Stored before issue #576: a public deny no longer applies, to anyone.
                grant(ANON_ROLE, "articles", "update", "deny"),
                grant("editor", "articles", "update", "allow"),
                grant("editor", "articles", "delete", "allow"),
                grant("no_deletes", "articles", "delete", "deny"),
                grant("no_reads", "articles", "select", "deny"),
            ],
            user_roles: vec![
                member("erin", "editor"),
                member("dana", "editor"),
                member("dana", "no_deletes"),
                member("rhea", "no_reads"),
                member("root", "admin"),
            ],
            collections: vec![Collection {
                collection: "articles".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        Access::build(snap).await.ok()
    }

    #[tokio::test]
    async fn deny_beats_allow() {
        let Some(a) = engine().await else {
            panic!("engine did not build");
        };
        let (erin, dana) = (a.caller_for("erin"), a.caller_for("dana"));
        assert!(a.can(&erin, "articles", "delete"));
        // dana holds the same allow through "editor", plus a deny from "no_deletes".
        assert!(!a.can(&dana, "articles", "delete"));
        assert!(a.can(&dana, "articles", "update"));
        assert!(matches!(
            a.require(&dana, "articles", "delete"),
            Err(ApiError::Forbidden)
        ));
        // Issue #544: what the admin is told the caller may do is the same decision, deny included.
        let (of_erin, of_dana) = (a.abilities(&erin), a.abilities(&dana));
        // Both also read the articles, through the public grant (issue #576).
        assert_eq!(
            of_erin.privileges("articles"),
            ["select", "update", "delete"]
        );
        assert_eq!(of_dana.privileges("articles"), ["select", "update"]);
        assert!(of_dana.allows("articles", "update") && !of_dana.allows("articles", "delete"));
        assert!(of_erin.privileges("headla:schema").is_empty() && !of_erin.superuser);
        assert!(of_erin.granted.iter().all(|(on, _)| on == "articles"));
        // Issue #576: a deny of the caller's own role still wins over the public allow.
        let rhea = a.caller_for("rhea");
        assert!(!a.can(&rhea, "articles", "select") && a.abilities(&rhea).granted.is_empty());
    }

    #[tokio::test]
    async fn built_in_roles_and_superusers() {
        let Some(a) = engine().await else {
            panic!("engine did not build");
        };
        assert!(a.can(&Caller::anon(), "articles", "select"));
        assert!(!a.can(&Caller::anon(), "articles", "update"));
        // Issue #744: the public insert grant stays with the public; a signed-in role does not get it.
        assert!(a.can(&Caller::anon(), "articles", "insert"));
        assert!(!a.can(&a.caller_for("nobody"), "articles", "insert"));
        assert!(!a.can(&a.caller_for("erin"), "articles", "insert"));
        // Superuser roles may do everything already: they are not linked to the public grants.
        let links = casbin::MgmtApi::get_grouping_policy(&a.enforcer);
        assert!(
            !links
                .iter()
                .any(|l| l[0] == role_subject("admin") && l[1] != "superuser"),
            "{links:?}"
        );
        // A signed-in user without roles only has `authenticated`, which grants nothing here, and the public role's grants
        // (issue #576): signing in never takes away what the public may read. The public role is not one of their roles.
        let nobody = a.caller_for("nobody");
        assert_eq!(nobody.roles, vec![AUTHENTICATED_ROLE.to_string()]);
        assert!(a.can(&nobody, "articles", "select"));
        assert!(!a.can(&nobody, "articles", "update"));
        assert_eq!(a.abilities(&nobody).privileges("articles"), ["select"]);
        // The public role requires two-factor sign-in here: that setting reaches no one who signs in, and it does not
        // take the requirement of the administrators away either.
        assert!(!a.requires_two_factor(&nobody.roles));
        assert!(!a.requires_two_factor(&a.caller_for("erin").roles));
        let root = a.caller_for("root");
        assert!(a.requires_two_factor(&root.roles));
        // A stored public deny no longer applies: the public still may not edit (it has no allow), an editor may.
        assert!(!a.can(&Caller::anon(), "articles", "update"));
        assert!(a.can(&a.caller_for("erin"), "articles", "update"));
        assert!(root.superuser && a.can(&root, "headla:schema", "delete"));
        // A superuser may do everything on every collection and every system resource (issue #544).
        let all = a.abilities(&root);
        assert!(all.superuser && all.privileges("headla:schema") == PRIVILEGES);
        assert_eq!(all.privileges("articles"), PRIVILEGES);
        assert_eq!(
            all.granted.len(),
            1 + headla_core::access::resources::all().len()
        );
        let only_reads = vec![("articles".to_string(), vec!["select"])];
        assert_eq!(a.abilities(&nobody).granted, only_reads);
    }

    #[tokio::test]
    async fn an_api_token_has_the_grants_of_its_role_and_the_public_ones() {
        let Some(a) = engine().await else {
            panic!("engine did not build");
        };
        let token = |role: &str| Caller {
            user: None,
            roles: vec![role.into()],
            superuser: false,
            ip: None,
            request: None,
            token: Some("t1".into()),
            session: None,
            two_factor_pending: false,
            agent: None,
            token_person: None,
            held: vec![],
        };
        let editor = token("editor");
        assert!(a.can(&editor, "articles", "update"));
        assert!(a.can(&editor, "articles", "delete"));
        // The public grants too (issue #576), unless its own role denies them, and nothing else.
        assert!(a.can(&editor, "articles", "select"));
        assert!(a.can(&token("no_deletes"), "articles", "select"));
        assert!(!a.can(&token("no_reads"), "articles", "select"));
        assert!(!a.can(&editor, "headla:users", "select"));
        assert!(!a.can(&token("no_deletes"), "articles", "delete"));
        // Only the public read grants come along (issue #744).
        assert!(!a.can(&editor, "articles", "insert"));
        // A caller without user and token is still anonymous.
        assert!(a.can(&Caller::anon(), "articles", "select"));
    }
}
