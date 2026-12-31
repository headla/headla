//! Who is asking, as worked out from their token.

use super::{ANON_KEY, ANON_ROLE, AUTHENTICATED_KEY, DB_ANON_ROLE, DB_AUTHENTICATED_ROLE};
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct Caller {
    pub user: Option<String>,
    /// The caller's own roles, including `anon` or `authenticated`; sorted.
    pub roles: Vec<String>,
    /// The ids whose grants the caller holds beyond those of `roles`: every role that one of its own roles is based on (issue #1128) and
    /// every access policy attached to one of all these (issue #1327), as `Snapshot::held` finds them; sorted. The two-factor rule and
    /// address lists of these roles bind the caller too (issue #1197); a policy has neither. Empty for
    /// anonymous and internal callers.
    pub held: Vec<String>,
    pub superuser: bool,
    /// Client address, recorded in the activity log.
    pub ip: Option<String>,
    /// The client's `User-Agent`, recorded in the activity log (the browser or device).
    pub agent: Option<String>,
    /// The request's reference (`x-request-id`), recorded in the activity log.
    pub request: Option<String>,
    /// The API token the request came with (None for people and anonymous requests).
    pub token: Option<String>,
    /// For an API token: the person who made it, under whom its writes are recorded (issue #742). The token itself stays no person,
    /// so it never meets a row policy about the signed-in person. None for every other caller and for a token no person made.
    pub token_person: Option<String>,
    /// The sign-in session the access token belongs to (None for API tokens, anonymous
    /// requests and internal work).
    pub session: Option<String>,
    /// A role of this person requires two-factor sign-in and they have not set it up: only
    /// what the setup needs is allowed.
    pub two_factor_pending: bool,
}

/// The kinds of caller, which a refusal speaks to differently (issue #578): only a person meets a rule about the signed-in person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallerKind {
    /// A signed-in person (a session).
    Person,
    /// A request made with an API token: it has a role, but belongs to no person.
    Token,
    /// A visitor who is not signed in.
    Anonymous,
    /// Work the server does itself (seeding, checks).
    Internal,
}

impl Caller {
    /// What kind of caller this is, from who it is and what it came with (not from a missing user alone).
    pub fn kind(&self) -> CallerKind {
        if self.user.is_some() {
            CallerKind::Person
        } else if self.token.is_some() {
            CallerKind::Token
        } else if self.roles.iter().any(|r| r == ANON_ROLE) && !self.superuser {
            CallerKind::Anonymous
        } else {
            CallerKind::Internal
        }
    }

    pub fn anon() -> Self {
        Caller {
            user: None,
            roles: vec![ANON_ROLE.into()],
            superuser: false,
            ip: None,
            request: None,
            token: None,
            session: None,
            two_factor_pending: false,
            agent: None,
            token_person: None,
            held: vec![],
        }
    }
    /// Internal work (seeding, checks): bypasses every rule.
    pub fn system(user: Option<String>) -> Self {
        Caller {
            user,
            roles: vec![],
            superuser: true,
            ip: None,
            request: None,
            token: None,
            session: None,
            two_factor_pending: false,
            agent: None,
            token_person: None,
            held: vec![],
        }
    }
    /// Does the caller hold the `privilege` grants of `role`? Those of its own roles, of the roles these are based on and
    /// of the access policies attached to any of them (`held`, issues #1128 and #1327), and the public role's read grants for everyone (issues #576, #744): signing in never takes away
    /// what the public may read, and nothing more of the public role comes along. The public role is not added to `roles`, so
    /// its settings (such as requiring two-factor sign-in) never reach anyone, and it cannot hold a deny, so only its allows count.
    pub fn holds_grants_of(&self, role: &str, privilege: &str) -> bool {
        super::is_shared(role, privilege) || self.roles.iter().chain(&self.held).any(|r| r == role)
    }
    /// The roles and access policies all of whose grants the caller holds: its own roles and `held`, sorted.
    pub fn granting_roles(&self) -> Vec<String> {
        let mut all = [self.roles.as_slice(), &self.held].concat();
        all.sort();
        all.dedup();
        all
    }
    /// The roles whose read grants the caller holds: those of `granting_roles` and the public role, sorted.
    pub fn read_roles(&self) -> Vec<String> {
        let mut all = self.granting_roles();
        all.push(ANON_ROLE.into());
        all.sort();
        all.dedup();
        all
    }
    /// The person a write is recorded under (`uploaded_by` and every other "made by" or "changed by" field, issue #742): the
    /// signed-in person, else the person who made the API token. None when there is no such person.
    pub fn recorded_person(&self) -> Option<&str> {
        self.user.as_deref().or(self.token_person.as_deref())
    }
    /// Claims handed to PostgreSQL as `request.jwt.claims` for row policies: `roles` are the caller's own roles, the roles these are
    /// based on and the access policies attached to any of them (`auth.roles()`, which filters may use), `read_roles` the roles whose read grants it holds (`auth.read_roles()`, read by
    /// read policies), `person` the person a write is recorded under (never read by a row policy). `headla-db` adds `me`, the fields of the
    /// signed-in person that rules may name (`auth.me()`, issue #1138), and `tz`, the project's zone, when it sets the claims; neither is
    /// given here.
    pub fn claims(&self) -> Value {
        json!({
            "sub": self.user,
            "person": self.recorded_person(),
            "role": if self.user.is_some() { AUTHENTICATED_KEY } else { ANON_KEY },
            "roles": self.granting_roles(),
            "read_roles": self.read_roles(),
        })
    }
    /// Database role requests of this caller run as.
    pub fn db_role(&self) -> &'static str {
        if self.user.is_some() {
            DB_AUTHENTICATED_ROLE
        } else {
            DB_ANON_ROLE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claims_and_database_role() {
        let anon = Caller::anon();
        assert_eq!(anon.claims()["role"], "anon");
        assert_eq!(anon.db_role(), DB_ANON_ROLE);
        let sys = Caller::system(Some("u1".into()));
        assert!(sys.superuser);
        assert_eq!(sys.claims()["sub"], "u1");
        assert_eq!(sys.db_role(), DB_AUTHENTICATED_ROLE);
        // Issue #742: a write is recorded under the signed-in person, or under the person who made the API token; the token
        // itself stays no person (`sub` is empty), so it never meets a row policy about the signed-in person.
        assert_eq!(sys.claims()["person"], "u1");
        let token = Caller {
            token: Some("t1".into()),
            token_person: Some("u2".into()),
            roles: vec!["author".into()],
            ..Caller::anon()
        };
        assert_eq!(token.recorded_person(), Some("u2"));
        assert_eq!(
            (
                token.claims()["sub"].clone(),
                token.claims()["person"].clone()
            ),
            (Value::Null, json!("u2"))
        );
        assert_eq!(token.db_role(), DB_ANON_ROLE);
        assert_eq!(token.kind(), CallerKind::Token);
        let nobodys = Caller {
            token_person: None,
            ..token
        };
        assert_eq!(nobodys.recorded_person(), None);
        assert_eq!(anon.claims()["person"], Value::Null);
    }

    // A new test: the closest, `claims_and_database_role`, checks what the database is told; the kind is what a refusal is told.
    #[test]
    fn the_kind_of_caller_comes_from_who_it_is_and_what_it_came_with() {
        assert_eq!(Caller::anon().kind(), CallerKind::Anonymous);
        assert_eq!(Caller::system(None).kind(), CallerKind::Internal);
        assert_eq!(Caller::system(Some("u1".into())).kind(), CallerKind::Person);
        let token = Caller {
            token: Some("t1".into()),
            roles: vec!["author".into()],
            ..Caller::anon()
        };
        assert_eq!(token.kind(), CallerKind::Token);
        let person = Caller {
            user: Some("u2".into()),
            token: None,
            ..token.clone()
        };
        assert_eq!(person.kind(), CallerKind::Person);
        let roleless = Caller {
            roles: vec![],
            ..Caller::anon()
        };
        assert_eq!(roleless.kind(), CallerKind::Internal);
    }

    /// Issue #576: a signed-in person and an API token also hold the public role's read grants, in the checks of the server and in
    /// the claims PostgreSQL reads, but the public role is never one of their roles (so its settings never reach them).
    /// Issue #744: only its read grants, and `roles` (what `auth.roles()` returns) stays the caller's own roles.
    #[test]
    fn everyone_holds_the_public_grants_without_holding_the_public_role() {
        let person = Caller {
            user: Some("u1".into()),
            roles: vec!["editor".into()],
            ..Caller::anon()
        };
        let token = Caller {
            token: Some("t1".into()),
            ..person.clone()
        };
        for who in [&person, &token, &Caller::anon()] {
            assert!(who.holds_grants_of(ANON_ROLE, "select"));
            let reads = who.claims()["read_roles"].clone();
            assert!(
                reads
                    .as_array()
                    .is_some_and(|r| r.iter().any(|x| x == ANON_ROLE)),
                "{reads}"
            );
        }
        for who in [&person, &token] {
            assert!(!who.holds_grants_of(ANON_ROLE, "insert"));
            assert!(!who.holds_grants_of(ANON_ROLE, "update"));
            assert!(!who.holds_grants_of(ANON_ROLE, "delete"));
            assert_eq!(who.claims()["roles"], json!(["editor"]));
        }
        assert!(Caller::anon().holds_grants_of(ANON_ROLE, "insert"));
        assert!(
            person.holds_grants_of("editor", "delete")
                && !person.holds_grants_of("author", "select")
        );
        assert_eq!(person.roles, vec!["editor".to_string()]);
        assert_eq!(person.claims()["read_roles"], json!([ANON_ROLE, "editor"]));
        assert_eq!(Caller::anon().claims()["roles"], json!([ANON_ROLE]));
        assert_eq!(Caller::anon().claims()["read_roles"], json!([ANON_ROLE]));
    }

    // New tests: the closest, `everyone_holds_the_public_grants_without_holding_the_public_role`, is about the public role, which
    // is never in `roles`; what a caller holds through a base is, so its claims are the other way round.
    /// Issue #1128: the database is told the own roles and the roles they are based on, so a policy of a base meets its members.
    #[test]
    fn claims_list_own_and_held_roles_sorted() {
        let lead = Caller {
            user: Some("u1".into()),
            roles: vec!["b".into(), "m".into()],
            held: vec!["a".into(), "z".into()],
            ..Caller::anon()
        };
        let claims = lead.claims();
        assert_eq!(claims["roles"], json!(["a", "b", "m", "z"]));
        assert_eq!(claims["read_roles"], json!([ANON_ROLE, "a", "b", "m", "z"]));
        assert!(lead.holds_grants_of("a", "delete") && lead.holds_grants_of("m", "delete"));
        assert!(!lead.holds_grants_of("other", "delete"));
    }

    #[test]
    fn claims_of_a_caller_who_holds_nothing_more_are_as_before() {
        let person = Caller {
            user: Some("u1".into()),
            roles: vec!["author".into(), "editor".into()],
            ..Caller::anon()
        };
        assert_eq!(
            person.claims().to_string(),
            concat!(
                r#"{"sub":"u1","person":"u1","role":"authenticated","roles":["author","editor"],"#,
                r#""read_roles":["018f0000-0000-7000-8000-000000000001","author","editor"]}"#
            )
        );
    }
}
