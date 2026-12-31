//! Which fields of a system resource the signed-in person may write (issue #1249): a grant to add or change people, or to change the project
//! settings, can be limited to some fields. The pages ask here before they draw a box, so a box outside the list is locked beforehand and
//! its refusal is not the first the person hears of it. While the abilities are unread or their read failed nothing is known, and an
//! unknown is never called closed (#544); the server still refuses every field outside the list.

use super::reads::Reads;
use crate::app::state::{AbilitiesRead, AppState, Rights};
use dioxus::prelude::*;

/// The fields that may be written: all of them, or the ones listed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Writes(Reads);

impl Writes {
    /// What the abilities say of the fields written with `privilege` (`insert` or `update`) on `on`. Only a list closes a field: a person
    /// who lacks the right altogether is told so by [`Rights`], not by a list.
    pub fn from(read: Option<&AbilitiesRead>, on: &str, privilege: &str) -> Writes {
        match read {
            Some(AbilitiesRead::Known(a)) if a.allows(on, privilege) => Writes(Reads::listed(
                a.write_fields(on, privilege).map(<[String]>::to_vec),
            )),
            _ => Writes::default(),
        }
    }

    /// Only these fields.
    #[cfg(test)]
    pub fn only(fields: &[&str]) -> Writes {
        Writes(Reads::only(fields))
    }

    /// On the person's own record the names, the address and the password are theirs without a grant (the server asks the list only
    /// for the roles and the status), so a list does not close them.
    pub fn own(self) -> Writes {
        Writes(
            self.0
                .with_open(&["email", "first_name", "last_name", "password"]),
        )
    }

    /// May every field be written?
    pub fn whole(&self) -> bool {
        self.0.whole()
    }

    /// May `field` be written?
    pub fn field(&self, field: &str) -> bool {
        self.0.field(field)
    }

    /// May the password be written?
    pub fn password(&self) -> bool {
        self.field("password")
    }
}

impl Rights {
    /// The fields the person signed in to `st` may write when they add an item (`insert`) to `on`.
    pub fn adds(st: &AppState, on: &str) -> Writes {
        Writes::from(st.abilities.read().as_ref(), on, "insert")
    }

    /// The fields the person signed in to `st` may write when they change an item (`update`) of `on`.
    pub fn changes(st: &AppState, on: &str) -> Writes {
        Writes::from(st.abilities.read().as_ref(), on, "update")
    }

    /// These rights for what needs the whole grant to change, such as lifting a lock or signing a device out: the server refuses it to a grant
    /// limited to some fields (issue #1140), so a limited change takes `change` away.
    pub fn whole_change(self, writes: &Writes) -> Rights {
        Rights {
            change: self.change && writes.whole(),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_wire::access_abilities::Abilities;

    const LIMITED: &str = r#"{"granted":[{"on":"headla:users","privileges":["select","insert","update"],"insert_fields":["email","id"],"update_fields":["first_name","id"]},{"on":"headla:settings","privileges":["select"]},{"on":"headla:jobs","privileges":["update"]}]}"#;

    // Closest test: `a_limited_read_names_its_fields_and_an_unknown_one_hides_nothing` (`reads.rs`), which is about the fields of a read.
    #[test]
    fn an_unread_list_closes_no_field() {
        let known = AbilitiesRead::Known(serde_json::from_str::<Abilities>(LIMITED).unwrap());
        let change = Writes::from(Some(&known), "headla:users", "update");
        assert_eq!(change, Writes::only(&["first_name", "id"]));
        assert!(change.field("first_name") && !change.field("email") && !change.whole());
        let add = Writes::from(Some(&known), "headla:users", "insert");
        assert!(add.field("email") && !add.field("first_name"));
        assert!(Writes::from(Some(&known), "headla:jobs", "update").whole());
        // A person with no right at all is no case of a list, and not "closed" by it either.
        assert!(Writes::from(Some(&known), "headla:settings", "update").whole());
        for unknown in [None, Some(&AbilitiesRead::Failed)] {
            let w = Writes::from(unknown, "headla:users", "update");
            assert!(w.whole() && w.field("email"), "an unknown closes nothing");
        }
    }

    // Closest test: `an_unread_list_closes_no_field` above, which reads the lists; this one is the viewer's own record.
    #[test]
    fn a_limited_list_leaves_the_own_names_address_and_password_open() {
        let own = Writes::only(&["status"]).own();
        for open in ["email", "first_name", "last_name", "password", "status"] {
            assert!(own.field(open), "{open}");
        }
        assert!(!own.field("roles") && !own.whole());
        assert!(Writes::default().own().whole());
    }

    #[test]
    fn a_limited_change_takes_the_actions_that_need_the_whole_grant_away() {
        let all = Rights::from(|_| true);
        assert_eq!(all.whole_change(&Writes::default()), all);
        let limited = all.whole_change(&Writes::only(&["status"]));
        assert_eq!(
            (limited.change, limited.create, limited.delete),
            (false, true, true)
        );
    }
}
