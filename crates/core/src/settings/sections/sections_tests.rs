//! Tests of the settings sections: the registry, and that the names the sections own are the names of the
//! whole settings table, in the order the API has always had.

use super::*;
use crate::settings::{FIELDS, PRIVATE_FIELDS, PUBLIC_FIELDS};

#[test]
fn the_sections_are_project_security_email_and_files_in_that_order() {
    assert_eq!(
        shared().ids().collect::<Vec<_>>(),
        ["project", "security", "email", "files"]
    );
    assert!(shared().duplicate_ids().is_empty());
}

#[test]
fn the_names_of_the_sections_are_the_names_of_the_table() {
    let all: Vec<&str> = shared()
        .all()
        .iter()
        .flat_map(|s| s.fields().iter().copied())
        .collect();
    assert_eq!(all, FIELDS.to_vec());
    let public: Vec<&str> = shared()
        .all()
        .iter()
        .flat_map(|s| s.public().iter().copied())
        .collect();
    assert_eq!(public, PUBLIC_FIELDS.to_vec());
    let private: Vec<&str> = all
        .iter()
        .copied()
        .filter(|f| !public.contains(f))
        .collect();
    assert_eq!(private, PRIVATE_FIELDS.to_vec());
}

#[test]
fn every_request_key_belongs_to_one_section_and_every_section_has_a_page_entry() {
    let mut keys: Vec<&str> = shared()
        .all()
        .iter()
        .flat_map(|s| s.keys().iter().copied())
        .collect();
    let n = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), n);
    for s in shared().all() {
        assert!(
            !s.meta().label.is_empty() && !s.meta().icon.is_empty(),
            "{}",
            s.id()
        );
    }
}
