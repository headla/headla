//! Everything access decisions need, loaded together and cached in Redis.

use super::id_types::KeyKind;
use super::{field::set_link_keys, Collection, KeyAlias};
use crate::access::{AccessPolicy, Grant, Role, RolePolicy, RowPolicy, UserRole};
use serde::{Deserialize, Serialize};

/// What a grant or a row policy belongs to: a role, or an access policy (issue #1182).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holder<'a> {
    /// The id a grant or row policy keeps as its `role_id`.
    pub id: &'a str,
    pub name: &'a str,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Snapshot {
    pub collections: Vec<Collection>,
    pub roles: Vec<Role>,
    /// The access policies, by name; no look-up of a role finds one (issue #1118), only [`Snapshot::holder`] does.
    #[serde(default)]
    pub policies: Vec<AccessPolicy>,
    pub grants: Vec<Grant>,
    pub row_policies: Vec<RowPolicy>,
    pub user_roles: Vec<UserRole>,
    /// Which access policies are attached to which roles (issue #1327); read through [`Snapshot::held`].
    #[serde(default)]
    pub role_policies: Vec<RolePolicy>,
    /// Old keys of renamed collections and fields that still work (issue #2).
    #[serde(default)]
    pub aliases: Vec<KeyAlias>,
}

impl Snapshot {
    /// Give every relation field the kind of key of the collection it points at (the ID type of that collection), so that a
    /// key is checked, bound and stored as that collection's keys are. Runs on every snapshot the database gives.
    pub fn link_keys(&mut self) {
        let kinds: std::collections::HashMap<String, KeyKind> = self
            .collections
            .iter()
            .map(|c| (c.collection.clone(), c.id_spec().key_kind()))
            .collect();
        for c in &mut self.collections {
            set_link_keys(&mut c.fields, &|name| kinds.get(name).copied());
        }
    }

    /// Whether `other` has the same data model: the collections with their fields and indexes. Who may do what can differ.
    pub fn has_the_model_of(&self, other: &Snapshot) -> bool {
        let model = |s: &Snapshot| serde_json::to_value(&s.collections).ok();
        model(self) == model(other)
    }

    pub fn collection(&self, name: &str) -> Option<&Collection> {
        self.collections.iter().find(|c| c.collection == name)
    }
    /// The role with this id or key (issue #282).
    pub fn role(&self, reference: &str) -> Option<&Role> {
        self.roles.iter().find(|r| r.is_named(reference))
    }
    /// The id of the role `reference` names (an id or a key), the one a row keeps.
    pub fn role_id(&self, reference: &str) -> Option<String> {
        self.role(reference).map(|r| r.id.clone())
    }
    /// The holder of permissions `reference` names: a role (by id or key) or an access policy (by id). Only a grant and a row policy may
    /// belong to a policy; whatever gives a person or a token a role asks [`Snapshot::role`].
    pub fn holder(&self, reference: &str) -> Option<Holder<'_>> {
        let role = self.role(reference).map(|r| Holder {
            id: &r.id,
            name: &r.name,
        });
        role.or_else(|| {
            let policy = self.policies.iter().find(|p| p.id == reference)?;
            Some(Holder {
                id: &policy.id,
                name: &policy.name,
            })
        })
    }
    /// Roles held by a user (without the built-in `authenticated`).
    pub fn roles_of(&self, user: &str) -> Vec<String> {
        self.user_roles
            .iter()
            .filter(|ur| ur.user_id == user)
            .map(|ur| ur.role_id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Field, FieldType};

    #[test]
    fn a_data_model_is_the_same_whoever_may_use_it_and_another_when_a_field_has_another_name() {
        let model = |field: &str| Snapshot {
            collections: vec![Collection {
                collection: "notes".into(),
                fields: vec![Field::new(field, FieldType::String)],
                ..Default::default()
            }],
            ..Default::default()
        };
        let granted = Snapshot {
            user_roles: vec![UserRole {
                user_id: "ada".into(),
                role_id: "editor".into(),
            }],
            ..model("title")
        };
        assert!(granted.has_the_model_of(&model("title")));
        assert!(!granted.has_the_model_of(&model("headline")));
    }
}
