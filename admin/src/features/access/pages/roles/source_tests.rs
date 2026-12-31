//! Tests of where the source of a cell leads and of the words about it (issue #1369).
//!
//! The closest tests are the ones of `inherited` in `base_policy_tests.rs`; they stop at who decides the cell, this file is about where
//! its source is managed and what the tooltips say, which they cannot reach.

use super::*;
use crate::i18n::set_language;

/// What READER, a base or an access policy that `holder` manages, says over the `own` level of STAFF.
pub(crate) fn from(policy: bool, holder: &str, own: Level) -> Inherited {
    Inherited {
        level: Level::All,
        sources: vec![Source {
            id: "reader".into(),
            name: "READER".into(),
            policy,
            holder: holder.into(),
            holder_name: holder.to_uppercase(),
        }],
        adds: false,
        fills: false,
        own,
        role_name: "STAFF".into(),
    }
}

/// The same with a level that denies.
fn denying(own: Level) -> Inherited {
    Inherited {
        level: Level::Blocked,
        ..from(true, "staff", own)
    }
}

#[test]
fn a_policy_is_managed_in_the_details_of_the_role_that_has_it() {
    // The policy is attached to the role that is open: its own Details tab, also when the role has a grant of its own.
    for own in [Level::No, Level::Some, Level::All] {
        assert_eq!(
            place_of(&from(true, "staff", own).sources[0], "staff"),
            Managed::DetailsHere
        );
    }
    // Attached to the base: the page of the base, on its Details tab.
    let of_base = from(true, "lead", Level::No).sources.remove(0);
    assert_eq!(
        place_of(&of_base, "staff"),
        Managed::Role {
            id: "lead".into(),
            details: true
        }
    );
    assert_eq!(opens(&of_base), "Opens the policies of LEAD");
    assert_eq!(offer(&of_base), "Open the policies of LEAD");
}

#[test]
fn a_base_is_managed_on_its_own_page() {
    for own in [Level::No, Level::Some, Level::All] {
        let base = from(false, "lead", own);
        assert_eq!(
            place_of(&base.sources[0], "staff"),
            Managed::Role {
                id: "lead".into(),
                details: false
            }
        );
        assert_eq!(
            (note(&base), opens(&base.sources[0])),
            ("from READER".into(), "Opens READER".into())
        );
    }
}

#[test]
fn the_words_tell_a_deny_from_a_wider_allow_and_name_the_role() {
    let more = from(true, "staff", Level::Some);
    let mut two = more.clone();
    two.sources.push(Source {
        name: "LEAD".into(),
        ..two.sources[0].clone()
    });
    assert_eq!(
        why(&more),
        "STAFF is set to Some here, but READER gives more."
    );
    assert_eq!(
        why(&two),
        "STAFF is set to Some here, but READER and LEAD give more."
    );
    assert_eq!(
        why(&denying(Level::All)),
        "STAFF is set to All here, but READER blocks it."
    );
    assert_eq!(why(&from(true, "staff", Level::No)), "");
    assert_eq!(why(&denying(Level::No)), "");
    let language = "ar";
    set_language(language);
    let (wide, deny) = (why(&more), why(&denying(Level::Some)));
    set_language("en");
    assert_ne!(wide, deny, "{language}");
    for said in [wide, deny] {
        assert!(
            said.contains("STAFF") && said.contains("READER") && !said.contains("is set to"),
            "{language}: {said}"
        );
    }
}

// The closest test is the one above; it cannot be extended, because its sources give more or block, and this one only fills fields in.
#[test]
fn a_source_that_only_fills_fields_in_is_not_said_to_give_more() {
    let mut one = Inherited {
        level: Level::Some,
        fills: true,
        ..from(false, "lead", Level::All)
    };
    assert_eq!(
        why(&one),
        "STAFF is set to All here, but READER fills in fields."
    );
    let language = "ar";
    set_language(language);
    let (fills, more) = (why(&one), why(&from(false, "lead", Level::All)));
    set_language("en");
    assert_ne!(fills, more, "{language}");
    assert!(
        fills.contains("STAFF") && fills.contains("READER") && !fills.contains("is set to"),
        "{language}: {fills}"
    );
    one.sources.push(Source {
        name: "LEAD".into(),
        ..one.sources[0].clone()
    });
    assert_eq!(
        why(&one),
        "STAFF is set to All here, but READER and LEAD fill in fields."
    );
}

// The closest test is the one above the last, which is about one sentence; this is how the tooltip puts the sentences together.
#[test]
fn the_tooltip_says_why_and_where_a_press_leads_and_nothing_empty() {
    let (alone, over) = (
        from(false, "lead", Level::No),
        from(false, "lead", Level::Some),
    );
    assert_eq!(tip("See", &alone, ""), "See");
    assert_eq!(tip("See", &alone, "Opens X"), "See. Opens X");
    assert_eq!(
        tip("See", &over, "Opens X"),
        "See. STAFF is set to Some here, but READER gives more. Opens X"
    );
}
