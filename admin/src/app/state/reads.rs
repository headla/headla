//! Which fields of a system resource the signed-in person may read (issue #1142): a grant to read people can be limited to some of them.
//! The server leaves a hidden field out of its answers; the pages ask here before they draw its column or box, so none stands there empty.
//! While the abilities are unread or their read failed nothing is known, and an unknown is never called hidden (#544).

use crate::app::state::{AbilitiesRead, AppState};
use dioxus::prelude::*;

/// The fields that may be read: all of them, or the ones listed; without the one a page leaves out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reads {
    listed: Option<Vec<String>>,
    left_out: Option<&'static str>,
}

impl Reads {
    /// What the person signed in to `st` may read of `on`.
    pub fn of(st: &AppState, on: &str) -> Reads {
        Reads::from(st.abilities.read().as_ref(), on)
    }

    /// The same from what the read of the abilities gave (none: not read yet).
    pub fn from(read: Option<&AbilitiesRead>, on: &str) -> Reads {
        match read {
            Some(AbilitiesRead::Known(a)) => {
                Reads::listed(a.read_fields(on).map(<[String]>::to_vec))
            }
            Some(AbilitiesRead::Failed) | None => Reads::default(),
        }
    }

    /// The fields of a list that may be absent (none: every field), for the lists of writes (`writes.rs`), which are read the same way.
    pub(super) fn listed(list: Option<Vec<String>>) -> Reads {
        Reads {
            listed: list,
            left_out: None,
        }
    }

    /// The same without `field`: its values say nothing to a person who may not read what they name (the ids of roles, issue #1759).
    pub fn without(self, field: &'static str) -> Reads {
        Reads {
            left_out: Some(field),
            ..self
        }
    }

    /// The same list with `open` added to it: fields that need no grant.
    pub(super) fn with_open(self, open: &[&str]) -> Reads {
        let listed = self.listed.map(|mut fields| {
            for o in open {
                if !fields.iter().any(|f| f == o) {
                    fields.push(o.to_string());
                }
            }
            fields
        });
        Reads { listed, ..self }
    }

    /// Only these fields.
    #[cfg(test)]
    pub fn only(fields: &[&str]) -> Reads {
        Reads::listed(Some(fields.iter().map(|f| f.to_string()).collect()))
    }

    /// May every field be read?
    pub fn whole(&self) -> bool {
        self.listed.is_none() && self.left_out.is_none()
    }

    /// May `field` be read?
    pub fn field(&self, field: &str) -> bool {
        let listed = self.listed.as_ref();
        self.left_out != Some(field)
            && listed.is_none_or(|fields| fields.iter().any(|f| f == field))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_wire::access_abilities::Abilities;

    // Closest test: `reading_is_known_only_from_known_abilities_and_an_unknown_is_never_closed` (`rights.rs`), which knows whether a
    // resource may be read at all; that file is near 300 lines, and this one is about its fields.
    #[test]
    fn a_limited_read_names_its_fields_and_an_unknown_one_hides_nothing() {
        const LIMITED: &str = r#"{"granted":[{"on":"headla:users","privileges":["select"],"read_fields":["email","id"]},{"on":"headla:jobs","privileges":["select"]}]}"#;
        let a: Abilities = serde_json::from_str(LIMITED).unwrap();
        let known = AbilitiesRead::Known(a);
        let people = Reads::from(Some(&known), "headla:users");
        assert_eq!(people, Reads::only(&["email", "id"]));
        assert!(!people.whole() && people.field("email") && !people.field("status"));
        assert!(Reads::from(Some(&known), "headla:jobs").whole());
        for unknown in [None, Some(&AbilitiesRead::Failed)] {
            let r = Reads::from(unknown, "headla:users");
            assert!(r.whole() && r.field("status"));
        }
        // Issue #1759: a field that is left out is gone from a whole read and from a list that names it.
        for all in [Reads::default(), Reads::only(&["email", "roles"])] {
            let r = all.without("roles");
            assert!(!r.whole() && !r.field("roles") && r.field("email"));
        }
    }
}
