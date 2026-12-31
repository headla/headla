//! Is a collection a junction, as the server tells it: by its two links, which only it links once (`headla_core::model::recipes::m2m`).

use super::{CollectionInfo, FieldInfo};
use headla_core::model::recipes::m2m;

impl CollectionInfo {
    /// The two links of the collection, when it is a junction.
    pub fn junction_links(&self) -> Option<[&FieldInfo; 2]> {
        self.links_without(None)
    }

    /// The two links of the collection when the index `left_out` is not counted (none when None).
    fn links_without(&self, left_out: Option<&str>) -> Option<[&FieldInfo; 2]> {
        let unique = self
            .indexes
            .iter()
            .filter(|i| i.unique && Some(i.name.as_str()) != left_out);
        m2m::linked_pair(unique.map(|i| i.fields.as_slice()), |key| {
            let mut links = self.fields.iter().filter(|f| f.points_at_one());
            links.find(|f| f.field == key)
        })
    }

    /// Is the field `key` the order of the links, which Headla fills in and which keeps its key? In a collection that is no junction a
    /// field of that name is a person's own (issue #1840).
    pub fn is_link_order(&self, key: &str) -> bool {
        let is_uuid = |f: &FieldInfo| f.field == key && f.kind == "uuid";
        key == m2m::LINK_ORDER && self.fields.iter().any(is_uuid) && self.junction_links().is_some()
    }

    /// Is the index `name` the one that keeps the order of the links: the collection has a link order with it and none without it? The
    /// server refuses to drop such an index (issue #1969).
    pub fn index_keeps_link_order(&self, name: &str) -> bool {
        self.is_link_order(m2m::LINK_ORDER) && self.links_without(Some(name)).is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_wire::model::Index;

    // Closest test: `a_junction_of_two_other_collections_keeps_its_key` in `relation_form.rs`, which asks for the key of a new junction.
    #[test]
    fn only_a_uuid_link_order_of_a_junction_is_the_order_of_its_links() {
        let field = |name: &str, kind: &str| FieldInfo::of_kinds(name, kind, &[]);
        let mut c = CollectionInfo {
            fields: vec![
                field("a", "m2o"),
                field("b", "m2o"),
                field("link_order", "uuid"),
                field("other", "uuid"),
            ],
            ..Default::default()
        };
        assert!(!c.is_link_order("link_order"), "no junction");
        c.indexes = vec![Index {
            fields: vec!["a".into(), "b".into()],
            unique: true,
            ..Default::default()
        }];
        assert!(c.is_link_order("link_order"));
        assert!(!c.is_link_order("other") && !c.is_link_order("a"));
        c.fields[2].kind = "integer".into();
        assert!(!c.is_link_order("link_order"), "another type");
        c.fields[2].kind = "uuid".into();
        c.indexes[0].unique = false;
        assert!(!c.is_link_order("link_order"), "a pair may be linked twice");
    }

    // Closest test: `only_a_uuid_link_order_of_a_junction_is_the_order_of_its_links` above, which sets up the same junction; it asks about a
    // field, this one about an index, so it cannot be extended.
    #[test]
    fn only_the_pair_index_of_a_junction_with_a_link_order_keeps_the_order() {
        let field = |name: &str, kind: &str| FieldInfo::of_kinds(name, kind, &[]);
        let index = |name: &str, fields: &[&str], unique: bool| Index {
            name: name.into(),
            fields: fields.iter().map(|f| f.to_string()).collect(),
            unique,
        };
        let mut c = CollectionInfo {
            fields: vec![
                field("a", "m2o"),
                field("b", "m2o"),
                field("link_order", "uuid"),
            ],
            indexes: vec![
                index("pair", &["a", "b"], true),
                index("by_b", &["b", "a"], false),
            ],
            ..Default::default()
        };
        assert!(c.index_keeps_link_order("pair"));
        assert!(!c.index_keeps_link_order("by_b"), "a plain index may go");
        c.indexes.push(index("pair_again", &["b", "a"], true));
        assert!(
            !c.index_keeps_link_order("pair"),
            "another unique pair index still makes it a junction"
        );
        c.indexes.remove(2);
        c.fields.remove(2);
        assert!(!c.index_keeps_link_order("pair"), "no link order");
    }
}
