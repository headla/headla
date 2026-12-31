//! The shape of `GET /users/me/abilities` (issue #544): what the signed-in person may do, by collection and system resource, and
//! [`Need`], what a page or a button of the admin needs. The admin hides what the person cannot use; the server still refuses it.

use serde::Serialize;

/// The privileges held on one collection or system resource (`articles`, `headla:users`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Granted {
    pub on: String,
    /// `select`, `insert`, `update` or `delete`; never empty.
    pub privileges: Vec<String>,
    /// The fields of a system resource a read is limited to; left out when every field may be read (issue #1142).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub read_fields: Option<Vec<String>>,
    /// The fields of a system resource a new item may be made with; left out when every field may be written (issue #1249).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub insert_fields: Option<Vec<String>>,
    /// The fields of a system resource a change may name; left out when every field may be written (issue #1249).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub update_fields: Option<Vec<String>>,
}

/// What the signed-in person may do. A collection or resource that is not listed is one they may not use at all.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Abilities {
    /// A superuser may do everything, also on a collection made after this was read.
    pub superuser: bool,
    pub granted: Vec<Granted>,
    /// The most entries one answer of this server holds: the largest `limit` of a list. A longer list is read page by page.
    pub max_limit: u64,
}

/// What a page or a control needs: nothing beyond being signed in, or one privilege on a collection or system resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    /// Every signed-in person (their account, the start page, an address that is no page).
    Anyone,
    /// A privilege (`select`, `insert`, `update`, `delete`) on a collection or a system resource (`headla:users`).
    Grant(String, &'static str),
}

impl Need {
    /// The need of `privilege` on `on`.
    pub fn on(on: impl Into<String>, privilege: &'static str) -> Need {
        Need::Grant(on.into(), privilege)
    }
}

impl Abilities {
    /// May the person use `privilege` on `on`?
    pub fn allows(&self, on: &str, privilege: &str) -> bool {
        self.superuser
            || self
                .granted
                .iter()
                .any(|g| g.on == on && g.privileges.iter().any(|p| p == privilege))
    }

    /// The fields of the system resource `on` the person may read; None: all of them. Without the right to read it there is none.
    pub fn read_fields(&self, on: &str) -> Option<&[String]> {
        if self.superuser {
            return None;
        }
        let read = |g: &&Granted| g.on == on && g.privileges.iter().any(|p| p == "select");
        match self.granted.iter().find(read) {
            Some(g) => g.read_fields.as_deref(),
            None => Some(&[]),
        }
    }

    /// The fields of the system resource `on` the person may write with `privilege` (`insert` or `update`); None: all of them. Without the
    /// right there are none (issue #1249).
    pub fn write_fields(&self, on: &str, privilege: &str) -> Option<&[String]> {
        if self.superuser {
            return None;
        }
        let held = |g: &&Granted| g.on == on && g.privileges.iter().any(|p| p == privilege);
        match self.granted.iter().find(held) {
            Some(g) if privilege == "insert" => g.insert_fields.as_deref(),
            Some(g) => g.update_fields.as_deref(),
            None => Some(&[]),
        }
    }

    /// Does the person have what `need` asks for?
    pub fn meets(&self, need: &Need) -> bool {
        match need {
            Need::Anyone => true,
            Need::Grant(on, privilege) => self.allows(on, privilege),
        }
    }
}

crate::json_read!(Granted {
    on,
    privileges: default,
    read_fields: default,
    insert_fields: default,
    update_fields: default
});

crate::json_read!(Abilities {
    superuser: default,
    granted: default,
    max_limit: default
});

#[cfg(test)]
mod tests {
    use super::*;

    /// What the server answered for the demo author, recorded.
    const AUTHOR: &str = r#"{"superuser":false,"granted":[{"on":"articles","privileges":["select","insert","update"]},{"on":"authors","privileges":["select"]}],"max_limit":10000}"#;

    #[test]
    fn the_abilities_are_read_and_written_as_the_server_wrote_them() {
        let a: Abilities = serde_json::from_str(AUTHOR).unwrap();
        assert_eq!(serde_json::to_string(&a).unwrap(), AUTHOR);
        assert_eq!(a.granted[1].privileges, ["select"]);
        assert_eq!(a.max_limit, 10_000);
    }

    #[test]
    fn a_need_is_met_only_by_the_privilege_it_names() {
        let a: Abilities = serde_json::from_str(AUTHOR).unwrap();
        assert!(a.meets(&Need::Anyone));
        assert!(a.meets(&Need::on("articles", "update")));
        assert!(!a.meets(&Need::on("articles", "delete")));
        assert!(
            a.meets(&Need::on("authors", "select")) && !a.meets(&Need::on("authors", "insert"))
        );
        assert!(!a.meets(&Need::on("headla:schema", "select")));
        // The same word on another target is not the grant.
        assert!(!a.allows("headla:articles", "select"));
    }

    // Closest test: `a_need_is_met_only_by_the_privilege_it_names`, whose recorded answer has no limited read; this one is about nothing else.
    #[test]
    fn a_limited_read_reaches_only_the_fields_it_names() {
        const LIMITED: &str = r#"{"superuser":false,"granted":[{"on":"headla:users","privileges":["select"],"read_fields":["email","id"]},{"on":"headla:jobs","privileges":["select"]},{"on":"headla:roles","privileges":["update"]}],"max_limit":10000}"#;
        let a: Abilities = serde_json::from_str(LIMITED).unwrap();
        assert_eq!(serde_json::to_string(&a).unwrap(), LIMITED);
        let fields = ["email".to_string(), "id".to_string()];
        assert_eq!(a.read_fields("headla:users"), Some(&fields[..]));
        assert_eq!(a.read_fields("headla:jobs"), None, "every field");
        // A grant to change is no grant to read, and neither is none at all.
        for on in ["headla:roles", "headla:schema"] {
            assert_eq!(a.read_fields(on), Some(&[][..]), "{on}");
        }
        let root = Abilities {
            superuser: true,
            ..Abilities::default()
        };
        assert_eq!(root.read_fields("headla:users"), None);
    }

    // Closest test: `a_limited_read_reaches_only_the_fields_it_names` above, which is about the list of a read; this is the list of a write.
    #[test]
    fn a_limited_write_reaches_only_the_fields_it_names() {
        const LIMITED: &str = r#"{"superuser":false,"granted":[{"on":"headla:users","privileges":["select","insert","update"],"insert_fields":["email","id"],"update_fields":["id","status"]},{"on":"headla:jobs","privileges":["update"]},{"on":"headla:roles","privileges":["select"]}],"max_limit":10000}"#;
        let a: Abilities = serde_json::from_str(LIMITED).unwrap();
        assert_eq!(serde_json::to_string(&a).unwrap(), LIMITED);
        let (made, changed) = (
            ["email", "id"].map(String::from),
            ["id", "status"].map(String::from),
        );
        assert_eq!(a.write_fields("headla:users", "insert"), Some(&made[..]));
        assert_eq!(a.write_fields("headla:users", "update"), Some(&changed[..]));
        assert_eq!(a.write_fields("headla:jobs", "update"), None, "every field");
        // Without the right to write there is no field, and a list of one right is none of another.
        for (on, privilege) in [
            ("headla:roles", "update"),
            ("headla:jobs", "insert"),
            ("headla:schema", "update"),
        ] {
            assert_eq!(
                a.write_fields(on, privilege),
                Some(&[][..]),
                "{on} {privilege}"
            );
        }
        let root = Abilities {
            superuser: true,
            ..Abilities::default()
        };
        assert_eq!(root.write_fields("headla:users", "update"), None);
    }

    #[test]
    fn nothing_read_allows_nothing_and_a_superuser_everything() {
        let none: Abilities = serde_json::from_str("{}").unwrap();
        assert!(!none.meets(&Need::on("articles", "select")) && none.meets(&Need::Anyone));
        let root: Abilities = serde_json::from_str(r#"{"superuser":true,"granted":[]}"#).unwrap();
        assert!(root.meets(&Need::on("made_after_sign_in", "delete")));
    }
}
