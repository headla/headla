//! What a caller may do, as a list: for every collection and every system resource, the privileges the grant check allows them
//! (issue #544). The admin asks for it once after sign-in and hides what the caller cannot use; it is made by the same decision
//! as every check of the server (`Access::can`, deny beats allow), and it never replaces that check.

use crate::columns::allowed_columns;
use crate::enforcer::Access;
use headla_core::*;

/// The privileges a caller holds, by collection or system resource. A target with no privilege is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Abilities {
    /// The caller is a superuser: they may do everything.
    pub superuser: bool,
    /// (collection or resource id, its privileges in the order of `PRIVILEGES`), collections first.
    pub granted: Vec<(String, Vec<&'static str>)>,
    /// The system resources whose read grant is limited to some fields, each with those fields and the id (issue #1142).
    pub limited: Vec<(String, Vec<String>)>,
    /// The system resources whose grant to add or change is limited to some fields: the resource, the privilege (`insert` or `update`) and
    /// those fields with the id (issue #1249).
    pub limited_write: Vec<(String, &'static str, Vec<String>)>,
}

impl Abilities {
    /// The privileges held on `on` (none: nothing).
    pub fn privileges(&self, on: &str) -> &[&'static str] {
        self.granted
            .iter()
            .find(|(target, _)| target == on)
            .map_or(&[], |(_, held)| held.as_slice())
    }

    /// May the caller use `privilege` on `on`?
    pub fn allows(&self, on: &str, privilege: &str) -> bool {
        self.privileges(on).contains(&privilege)
    }

    /// The fields of the system resource `on` a read is limited to; None: no limit.
    pub fn read_fields(&self, on: &str) -> Option<&[String]> {
        self.limited
            .iter()
            .find(|(target, _)| target == on)
            .map(|(_, fields)| fields.as_slice())
    }

    /// The fields of the system resource `on` a grant of `privilege` (`insert` or `update`) is limited to; None: no limit.
    pub fn write_fields(&self, on: &str, privilege: &str) -> Option<&[String]> {
        let of = |(target, held, _): &&(String, &'static str, Vec<String>)| {
            target == on && *held == privilege
        };
        self.limited_write
            .iter()
            .find(of)
            .map(|(_, _, fields)| fields.as_slice())
    }

    /// The admin's areas (`can_manage` of `/users/me`): each system resource of every domain by its name without `headla:`, and whether the
    /// caller may open its page, which needs [`AREA_PRIVILEGE`] on it as the admin's routes do (`Screen::needs`).
    pub fn areas(&self) -> Vec<(&'static str, bool)> {
        resources::all()
            .into_iter()
            .map(|r| {
                let area = r.id.strip_prefix("headla:").unwrap_or(r.id);
                (area, self.allows(r.id, AREA_PRIVILEGE))
            })
            .collect()
    }
}

/// The privilege the page of an area needs on its system resource: reading it (the admin's list and settings pages need `select`).
pub const AREA_PRIVILEGE: &str = "select";

/// The privileges that write fields, whose lists the abilities tell (issue #1249).
const WRITES: [&str; 2] = ["insert", "update"];

impl Access {
    /// Everything `caller` may do on the collections of the model and on the system resources of every domain.
    pub fn abilities(&self, caller: &Caller) -> Abilities {
        let collections = self
            .snap
            .collections
            .iter()
            .map(|c| (c.collection.as_str(), &PRIVILEGES[..]));
        let resources = resources::all().into_iter().map(|r| (r.id, r.actions));
        let limited = resources::all()
            .into_iter()
            .filter(|r| self.can(caller, r.id, "select"))
            .filter_map(|r| {
                let fields = allowed_columns(&self.snap, caller, r.id, "select")?;
                Some((r.id.to_string(), fields))
            })
            .collect();
        let limited_write = resources::all()
            .into_iter()
            .flat_map(|r| WRITES.map(|p| (r.id, p)))
            .filter(|(on, p)| self.can(caller, on, p))
            .filter_map(|(on, p)| {
                let fields = allowed_columns(&self.snap, caller, on, p)?;
                Some((on.to_string(), p, fields))
            })
            .collect();
        let granted = collections
            .chain(resources)
            .filter_map(|(on, actions)| {
                let held: Vec<&'static str> = actions
                    .iter()
                    .copied()
                    .filter(|p| self.can(caller, on, p))
                    .collect();
                (!held.is_empty()).then(|| (on.to_string(), held))
            })
            .collect();
        Abilities {
            superuser: caller.superuser,
            granted,
            limited,
            limited_write,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: the one below, which writes the abilities by hand; this one reads them from grants, so it needs an engine.
    /// Issue #1142: a read of a system area that is limited to some fields says which, and a whole one or none says nothing.
    #[tokio::test]
    async fn a_limited_read_of_an_area_names_its_fields() {
        let mut people = Grant::whole("editor", "headla:users", "select", "allow");
        people.columns = Some(vec!["status".into(), "email".into()]);
        // A list on an area the caller may not read, and one on a right to change: neither is a limited read.
        let mut settings = Grant::whole("editor", "headla:settings", "update", "allow");
        settings.columns = Some(vec!["project_name".into()]);
        let jobs = Grant::whole("editor", "headla:jobs", "select", "allow");
        let snap = Snapshot {
            user_roles: vec![UserRole {
                user_id: "e".into(),
                role_id: "editor".into(),
            }],
            grants: vec![people, settings, jobs],
            ..Default::default()
        };
        let access = Access::build(snap).await.unwrap();
        let may = access.abilities(&access.caller_for("e"));
        let fields = ["email", "id", "status"].map(String::from).to_vec();
        assert_eq!(
            may.limited,
            vec![("headla:users".to_string(), fields.clone())]
        );
        assert_eq!(may.read_fields("headla:users"), Some(fields.as_slice()));
        assert_eq!(
            (
                may.read_fields("headla:jobs"),
                may.read_fields("headla:settings")
            ),
            (None, None)
        );
        let root = access.abilities(&Caller::system(None));
        assert!(root.superuser && root.limited.is_empty());
    }

    // Closest test: `a_limited_read_of_an_area_names_its_fields` above, which builds the same engine for the lists of a read; this one is
    // about the lists of an add and of a change, so its grants are others.
    /// Issue #1249: a limited grant to add or change says which fields, a whole one or a limited one on a right the caller lacks says nothing.
    #[tokio::test]
    async fn a_limited_write_of_an_area_names_its_fields() {
        let limit = |on: &str, privilege: &str, columns: &[&str]| {
            let mut g = Grant::whole("editor", on, privilege, "allow");
            g.columns = Some(columns.iter().map(|c| c.to_string()).collect());
            g
        };
        let snap = Snapshot {
            user_roles: vec![UserRole {
                user_id: "e".into(),
                role_id: "editor".into(),
            }],
            grants: vec![
                limit("headla:users", "update", &["status", "first_name"]),
                limit("headla:users", "insert", &["email"]),
                Grant::whole("editor", "headla:jobs", "update", "allow"),
                // A list on the right to read is no list of what may be written.
                limit("headla:roles", "select", &["name"]),
            ],
            ..Default::default()
        };
        let access = Access::build(snap).await.unwrap();
        let may = access.abilities(&access.caller_for("e"));
        let changed = ["first_name", "id", "status"].map(String::from);
        let made = ["email", "id"].map(String::from);
        assert_eq!(
            may.write_fields("headla:users", "update"),
            Some(&changed[..])
        );
        assert_eq!(may.write_fields("headla:users", "insert"), Some(&made[..]));
        assert_eq!(
            may.write_fields("headla:jobs", "update"),
            None,
            "a whole grant"
        );
        assert_eq!(
            may.write_fields("headla:roles", "update"),
            None,
            "no right, no list"
        );
        assert_eq!(may.limited_write.len(), 2);
        assert!(access
            .abilities(&Caller::system(None))
            .limited_write
            .is_empty());
    }

    /// Review of #544: the areas of `/users/me` come from the resources of every domain and the privilege their pages need, so the Settings
    /// area is open to a role that may read the settings (its page needs `select`, not `update`) and a new resource is an area unasked.
    #[test]
    fn the_areas_are_every_system_resource_with_the_privilege_its_page_needs() {
        let may = Abilities {
            superuser: false,
            granted: vec![
                ("articles".into(), vec!["select"]),
                ("headla:settings".into(), vec!["select"]),
                ("headla:schema".into(), vec!["update"]),
            ],
            ..Abilities::default()
        };
        let areas = may.areas();
        let ids: Vec<String> = resources::all().iter().map(|r| r.id.to_string()).collect();
        let named: Vec<String> = areas.iter().map(|(a, _)| format!("headla:{a}")).collect();
        assert_eq!(named, ids);
        let open: Vec<&str> = areas
            .iter()
            .filter(|(_, ok)| *ok)
            .map(|(a, _)| *a)
            .collect();
        assert_eq!(open, vec!["settings"]);
    }
}
